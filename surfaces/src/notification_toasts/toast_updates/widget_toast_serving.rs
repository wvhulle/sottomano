use std::{iter, mem};

use iced::Task;
use sottomano_system_readings::{
    desktop_notifications::notification_data::{CloseReason, NotificationBody},
    desktop_windows_apps::{terminal_pairing::WindowProcesses, window_edge_placement::Placement},
};
use sottomano_toml_config::Config;

use super::super::{
    NotificationLayer, SnoozedOngoingToast, ToastAdmission,
    toast_lifecycle::{Notification, ToastContent, ToastKind},
};
use crate::{
    background_runtime::clock::Clock,
    notification_toasts::{
        ToastLayerHost,
        announced_change::{ChangeSinceScan, ChangeToastRequest},
        ongoing_toast::{OngoingKey, OngoingToast},
        toast_identity::ToastId,
        toast_requests::ToastRequests,
    },
};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub fn show_widget_toasts<Interaction>(
        &mut self,
        requests: ToastRequests<Interaction>,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
    ) -> Task<Routed>
    where
        Routed: From<Interaction>,
    {
        let ongoing_toasts = self.show_ongoing_toasts(
            requests
                .ongoing_toasts
                .into_iter()
                .map(|ongoing_toast| ongoing_toast.map_messages(Routed::from))
                .collect(),
            placement,
            window_processes,
            config,
            clock,
        );
        let changes: Vec<ChangeToastRequest<Routed>> = requests
            .changes
            .into_iter()
            .map(|sample| sample.map_message(Routed::from))
            .collect();
        let previous_changes = mem::replace(&mut self.previous_changes, changes.clone());
        let change_toasts: Vec<Task<Routed>> = changes
            .into_iter()
            .filter(|sample| sample.change_since(&previous_changes) == ChangeSinceScan::Changed)
            .map(|sample| {
                let announcement = ToastContent::change_announcement(
                    sample,
                    config.notification_toasts.lifetime.level_change_timeout,
                    clock.wall,
                );
                self.admit(announcement, placement, window_processes, config, clock)
            })
            .collect();
        Task::batch(iter::once(ongoing_toasts).chain(change_toasts))
    }

    fn show_ongoing_toasts(
        &mut self,
        active: Vec<OngoingToast<Routed>>,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
    ) -> Task<Routed> {
        if let ToastAdmission::HoldingForQuietHours { .. } = self.admission {
            return Task::none();
        }
        self.snoozed.retain(|snoozed| {
            active
                .iter()
                .any(|toast| toast.key == snoozed.key && toast.severity <= snoozed.snoozed_at)
        });
        let cleared: Vec<ToastId> = self
            .showing()
            .filter(|toast| {
                matches!(&toast.kind, ToastKind::Ongoing { key: shown, .. }
                    if matches!(shown, OngoingKey::Sample(_) | OngoingKey::SampleDetail { .. })
                        && !active.iter().any(|toast| toast.key == *shown))
            })
            .map(|toast| toast.id.clone())
            .collect();
        let closed = self.close_all(cleared, CloseReason::ClosedByCall, config, clock.instant);
        self.live.iter_mut().for_each(|notif| {
            if let ToastKind::Ongoing {
                key,
                indicator_controls,
                ..
            } = &mut notif.kind
                && let Some(served) = active.iter().find(|toast| toast.key == *key)
            {
                indicator_controls.clone_from(&served.indicator_controls);
            }
        });
        let to_raise: Vec<OngoingToast<Routed>> = active
            .into_iter()
            .filter(|toast| !self.snoozed.iter().any(|snoozed| snoozed.key == toast.key))
            .filter(|toast| {
                !self.showing().any(|notif| {
                    notif.ongoing_key() == Some(&toast.key)
                        && notif.data.severity >= toast.severity
                        && notif.data.body == NotificationBody::from(&toast.body)
                        && notif.data.progress == toast.progress
                })
            })
            .collect();
        let raised: Vec<Task<Routed>> = to_raise
            .into_iter()
            .map(|toast| {
                let ongoing = self.ongoing_content(toast);
                self.show(ongoing, placement, window_processes, config, clock)
            })
            .collect();
        Task::batch(iter::once(closed).chain(raised))
    }

    pub(super) fn ongoing_content(&self, mut toast: OngoingToast<Routed>) -> ToastContent<Routed> {
        if let Some(since) = self
            .showing()
            .find(|notif| notif.ongoing_key() == Some(&toast.key))
            .and_then(Notification::ongoing_since)
        {
            toast.since = since;
        }
        ToastContent::ongoing(toast)
    }

    pub(super) fn snooze_ongoing_toast(&mut self, toast_id: &ToastId) {
        let snoozed = self
            .showing()
            .find(|toast| toast.id == *toast_id)
            .and_then(|toast| match &toast.kind {
                ToastKind::Ongoing { key, .. } => Some(SnoozedOngoingToast {
                    key: key.clone(),
                    snoozed_at: toast.data.severity,
                }),
                ToastKind::Event { .. } => None,
            });
        self.snoozed.extend(snoozed);
    }
}
