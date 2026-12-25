use std::{
    borrow::Cow,
    path::{Path, PathBuf},
    time::SystemTime,
};

use iced::{Task, time::Instant};
use maud::html;
use sottomano_compositor_model::compositor_requests::CompositorRequestFailure;
use sottomano_system_readings::{
    desktop_notifications::notification_data::{CloseReason, NotificationBody, NotificationData},
    source_loops::ChangeWatchFailure,
    system_protocol_clients::bus_connection_lifecycle::{
        BusConnectionLoss, BusDaemonUnit, MessageBus,
    },
};
use sottomano_toml_config::{Config, LoadError, severity::Severity};

use super::{
    super::{NotificationLayer, toast_lifecycle::ToastContent},
    StoppedChangeWatch,
};
use crate::{
    hover_cards::PopupMessage,
    icon_catalog::drawable_icon_catalog::IconThemeProblem,
    notification_toasts::{
        ToastLayerHost,
        ongoing_toast::{OngoingKey, OngoingToast, ToastBody},
        toast_identity::ToastId,
    },
};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    #[must_use]
    pub fn config_error_toast(
        &self,
        path: &Path,
        error: &LoadError,
        raised_at: SystemTime,
    ) -> ToastContent<Routed> {
        let body = match error {
            LoadError::Invalid(parse_error) => html! { pre { (parse_error) } },
            other_error => html! { (other_error) },
        };
        self.ongoing_content(
            OngoingToast::new(
                "Configuration".into(),
                OngoingKey::ConfigFile,
                Severity::Critical,
                Cow::Owned(format!("Invalid configuration in {}", path.display())),
                raised_at,
                Routed::from(PopupMessage::OpenUrl(path.display().to_string())),
            )
            .with_body(body),
        )
    }

    #[must_use]
    pub fn compositor_failure_toast(
        &self,
        failure: &CompositorRequestFailure,
        raised_at: SystemTime,
    ) -> ToastContent<Routed> {
        let data = NotificationData {
            severity: Severity::Warning,
            body: NotificationBody::from(ToastBody::from(html! {
                (failure.reason())
                pre { (failure.request()) }
            })),
            ..NotificationData::shell_notification(failure.summary())
        };
        ToastContent::shell_failure(
            ToastId::CompositorFailure(failure.request().to_string()),
            data,
            Routed::from(PopupMessage::CopyText(failure.to_string())),
            raised_at,
        )
    }

    #[must_use]
    pub fn change_watch_failure_toast(
        &self,
        stopped_watch: StoppedChangeWatch,
        failure: &ChangeWatchFailure,
        raised_at: SystemTime,
    ) -> ToastContent<Routed> {
        let data = NotificationData {
            severity: Severity::Warning,
            body: NotificationBody::from(ToastBody::from(html! {
                (stopped_watch.stale_consequence())
                pre { (failure.to_string()) }
            })),
            ..NotificationData::shell_notification("A change watch stopped")
        };
        ToastContent::shell_failure(
            ToastId::ChangeWatchFailure(stopped_watch),
            data,
            Routed::from(PopupMessage::CopyText(failure.to_string())),
            raised_at,
        )
    }

    #[must_use]
    pub fn missing_terminal_toast(
        &self,
        terminal_program: PathBuf,
        raised_at: SystemTime,
    ) -> ToastContent<Routed> {
        let program_text = terminal_program.display().to_string();
        let data = NotificationData {
            severity: Severity::Warning,
            body: NotificationBody::from(ToastBody::from(html! {
                "This program is not installed, or not on the bar's PATH:"
                pre { (program_text) }
            })),
            ..NotificationData::shell_notification("Could not open a terminal")
        };
        ToastContent::shell_failure(
            ToastId::MissingTerminal(terminal_program),
            data,
            Routed::from(PopupMessage::CopyText(program_text)),
            raised_at,
        )
    }

    #[must_use]
    pub fn icon_theme_problem_toast(
        &self,
        problem: &IconThemeProblem,
        raised_at: SystemTime,
    ) -> ToastContent<Routed> {
        self.ongoing_content(
            OngoingToast::new(
                "Icon theme".into(),
                OngoingKey::IconTheme,
                Severity::Critical,
                Cow::Owned(problem.to_string()),
                raised_at,
                Routed::from(PopupMessage::CopyText(problem.to_string())),
            )
            .with_body(html! { (problem) }),
        )
    }

    #[must_use]
    pub fn bus_connection_lost_toast(
        &self,
        bus: MessageBus,
        loss: &BusConnectionLoss,
        raised_at: SystemTime,
    ) -> ToastContent<Routed> {
        let summary = format!("{bus} connection lost");
        self.ongoing_content(
            OngoingToast::new(
                Cow::Owned(summary),
                OngoingKey::BusConnection(bus),
                Severity::Critical,
                Cow::Owned(loss.to_string()),
                raised_at,
                Routed::from(PopupMessage::CopyText(loss.to_string())),
            )
            .with_body(match loss {
                BusConnectionLoss::DroppedByDaemon {
                    daemon_unit: BusDaemonUnit::Systemd(daemon_unit),
                    ..
                } => html! {
                    (loss) br; "`journalctl -b -u " (daemon_unit) "` says why." br;
                    "Services → Message buses reconnects it."
                },
                BusConnectionLoss::DroppedByDaemon { .. } | BusConnectionLoss::ConnectFailed(_) => {
                    html! { (loss) br; "Services → Message buses reconnects it." }
                }
            }),
        )
    }

    pub fn withdraw_ongoing(
        &mut self,
        key: &OngoingKey,
        config: &Config,
        now: Instant,
    ) -> Task<Routed> {
        let ongoing = ToastId::Ongoing(key.clone());
        let shown: Vec<ToastId> = self
            .showing()
            .filter(|notif| notif.id == ongoing)
            .map(|toast| toast.id.clone())
            .collect();
        self.close_all(shown, CloseReason::ClosedByCall, config, now)
    }
}
