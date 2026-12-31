mod command_finished_toasts;
mod quiet_hours_holding;
mod shell_failure_toasts;
mod shell_notice_serving;
mod toast_action_invocation;
mod toast_lifecycle_updates;
mod toast_preference_updates;
mod widget_toast_serving;

use iced::{
    Task,
    futures::{StreamExt, stream},
    time::Instant,
    window::Id,
};
use quiet_hours_holding::hold_while_quiet;
use sottomano_system_commands::desktop_notifications::{
    alert_sound_policy::{ToastActions, ToastSlot},
    freedesktop_notification_signals::notification_signal_sink,
};
use sottomano_system_readings::{
    desktop_notifications::notification_data::{
        CloseReason, FocusedWindowPolicy, Outbound, Residency, SenderBusBinding,
    },
    desktop_windows_apps::{terminal_pairing::WindowProcesses, window_edge_placement::Placement},
    login_session_presence::sender_login_origin::SenderLoginOrigin,
};
use sottomano_toml_config::Config;
use toast_action_invocation::DesktopWindows;

use super::{
    DEFAULT_ACTION, HoveredToast, NotificationLayer, SignalConnection, ToastAdmission,
    toast_card::toast_card_icons::{self, CardIcons},
    toast_chimes::{Chime, arrival_chime, preview_sound, ring_chime},
    toast_lifecycle::{
        BodyClick, CardStart, EventSource, ExitPace, Notification, ToastContent, ToastKind,
        ToastPresence,
        toast_countdown::{Countdown, lifetime},
    },
    toast_placement::{AnchoredWindowFocus, ToastWindow, delegated_sender_window, placement_for},
};
use crate::{
    background_runtime::clock::Clock,
    notification_toasts::{
        ToastLayerHost,
        toast_identity::{ToastId, closed_signals},
        toast_lifecycle::{CardSettling, toast_countdown::CountdownExpiry},
        toast_messages::{NotificationMessage, ToastActivationMessage},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoppedChangeWatch {
    ConfigFile,
}

impl StoppedChangeWatch {
    const fn stale_consequence(self) -> &'static str {
        match self {
            StoppedChangeWatch::ConfigFile => {
                "Edits to the config file are not picked up until the shell restarts."
            }
        }
    }
}

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub fn update(
        &mut self,
        message: NotificationMessage,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
    ) -> Task<Routed> {
        let handled = match message {
            NotificationMessage::Connected(signals) => {
                self.signal_connection = SignalConnection::Connected(signals);
                Task::none()
            }
            NotificationMessage::Served { id, data } => self.admit(
                ToastContent {
                    id: ToastId::Bus(id),
                    data: *data,
                    kind: ToastKind::Event {
                        at: clock.wall,
                        source: EventSource::DbusClient,
                    },
                    body_click: BodyClick::DbusDefaultAction,
                    routed_actions: Vec::new(),
                },
                placement,
                window_processes,
                config,
                clock,
            ),
            NotificationMessage::Activation(activation) => self.update_activation(
                activation,
                placement,
                window_processes,
                config,
                toast_surface_on,
            ),
            NotificationMessage::Lifecycle(lifecycle) => {
                self.update_lifecycle(lifecycle, config, clock, toast_surface_on)
            }
            NotificationMessage::Preference(preference) => {
                self.update_preference(preference, placement, config)
            }
            NotificationMessage::QuietPhaseChanged(quiet_phase) => {
                self.change_quiet_phase(quiet_phase, placement, window_processes, config, clock)
            }
            NotificationMessage::PreviewSound(sound_choice) => preview_sound(sound_choice),
        };
        Task::batch([handled, self.release_orphaned_keyboard()])
    }

    fn update_activation(
        &mut self,
        message: ToastActivationMessage,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        toast_surface_on: &dyn Fn(&str) -> Option<Id>,
    ) -> Task<Routed> {
        let desktop_windows = DesktopWindows {
            placement,
            window_processes,
        };
        match message {
            ToastActivationMessage::BodyClicked(id) => self.activate_action(
                id,
                DEFAULT_ACTION,
                desktop_windows,
                config,
                toast_surface_on,
            ),
            ToastActivationMessage::ActionClicked { id, key } => {
                self.activate_action(id, &key, desktop_windows, config, toast_surface_on)
            }
            ToastActivationMessage::DefaultActivated { id, token } => {
                self.invoke_default(id, token, config)
            }
        }
    }

    pub fn admit(
        &mut self,
        toast: ToastContent<Routed>,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
    ) -> Task<Routed> {
        if toast.data.sender_login == SenderLoginOrigin::RemoteLogin {
            return self.emit_in_order(closed_signals([toast.id], CloseReason::Dismissed));
        }
        match (&mut self.admission, &toast.data.sender_binding) {
            (ToastAdmission::Showing, _) => {
                self.show(toast, placement, window_processes, config, clock)
            }
            (
                ToastAdmission::HoldingForQuietHours { .. },
                SenderBusBinding::ClosesWithSender(_),
            ) => self.emit_in_order(closed_signals([toast.id], CloseReason::Dismissed)),
            (ToastAdmission::HoldingForQuietHours { held }, SenderBusBinding::Unbound) => {
                hold_while_quiet(held, &self.signal_connection, toast)
            }
        }
    }

    pub(super) fn show(
        &mut self,
        toast: ToastContent<Routed>,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
    ) -> Task<Routed> {
        let settings = self.settings;
        let data = &toast.data;
        let id = toast.id.clone();
        let window = ToastWindow::resolve(data, placement, window_processes);
        if data.focused_window == FocusedWindowPolicy::Skip
            && window.focus_within(placement) == AnchoredWindowFocus::Focused
        {
            return self.emit_in_order(closed_signals([id], CloseReason::Dismissed));
        }
        let mut tasks = Vec::new();
        if let Some(window) = delegated_sender_window(data, placement, window_processes) {
            let superseded: Vec<ToastId> = self
                .showing()
                .filter(|shown| shown.id != id)
                .filter(|shown| shown.place.window == ToastWindow::Anchored(window))
                .filter(|shown| shown.data.app_name == data.app_name)
                .filter(|shown| shown.data.stack_tag.yields_window_to(&data.stack_tag))
                .map(|shown| shown.id.clone())
                .collect();
            tasks.push(self.close_all(superseded, CloseReason::Undefined, config));
        }
        let icons = toast
            .kind
            .glyph()
            .map_or_else(|| toast_card_icons::resolve_icons(data), CardIcons::from);
        let now = clock.instant;
        let countdown = Countdown::counting(
            lifetime(
                data.expire_timeout,
                data.severity,
                &config.notification_toasts.lifetime,
            ),
            now,
        );
        let place = placement_for(window, placement, settings, config);
        let stacked_predecessors = self.stacked_predecessors(&id, data);
        let toast_slot = self
            .showing()
            .filter(|shown| shown.id == id || stacked_predecessors.contains(&shown.id))
            .map(|shown| shown.data.severity)
            .max()
            .map_or(ToastSlot::Vacant, |shown_severity| ToastSlot::Occupied {
                shown_severity,
            });
        let offered_actions = if data.actions.is_empty() && toast.routed_actions.is_empty() {
            ToastActions::Actionless
        } else {
            ToastActions::Actionable
        };
        let chime = arrival_chime(
            data,
            offered_actions,
            toast_slot,
            settings.alert_sound,
            &config.toast_sounds,
        );
        tasks.push(self.close_all(stacked_predecessors, CloseReason::Undefined, config));
        let shown = self.live.iter_mut().find(|live_notification| {
            live_notification.id == id && live_notification.presence == ToastPresence::Shown
        });
        if let Some(shown) = shown {
            shown.replace_content(toast, icons, countdown, place);
            match shown.settling {
                CardSettling::Settled => {
                    tasks.push(ring_chime(chime));
                }
                CardSettling::Appearing => {
                    if let Chime::Awaiting { .. } = chime {
                        shown.chime = chime;
                    }
                }
            }
        } else {
            self.live
                .retain(|live_notification| live_notification.id != id);
            self.live.push(Notification::appearing(
                toast,
                CardStart {
                    icons,
                    countdown,
                    chime,
                },
                place,
            ));
        }
        self.sync_countdowns(now);
        Task::batch(tasks)
    }

    pub fn on_compositor_changed(
        &mut self,
        placement: &Placement,
        config: &Config,
    ) -> Task<Routed> {
        let stale: Vec<ToastId> = self
            .showing()
            .filter(|notif| {
                let window = notif.place.window;
                let window_owned = notif.routed_actions.is_empty()
                    && notif
                        .data
                        .actions
                        .iter()
                        .all(|action| matches!(action.key.as_str(), "move" | "quit"));
                window != ToastWindow::Unanchored
                    && window_owned
                    && window.open_in(placement).is_none()
            })
            .map(|notif| notif.id.clone())
            .collect();
        let returned_to: Vec<ToastId> = self
            .showing()
            .filter(|notif| notif.data.residency == Residency::Transient)
            .filter(|notif| notif.place.window_focus != AnchoredWindowFocus::Focused)
            .filter(|notif| {
                notif.place.window.focus_within(placement) == AnchoredWindowFocus::Focused
            })
            .map(|notif| notif.id.clone())
            .collect();
        let closed = self.close_all(stale, CloseReason::Undefined, config);
        let dismissed = self.close_all(returned_to, CloseReason::Dismissed, config);
        self.reposition(placement, config);
        Task::batch([closed, dismissed, self.release_orphaned_keyboard()])
    }

    pub(super) fn expire(&mut self, config: &Config, now: Instant) -> Task<Routed> {
        let expired: Vec<ToastId> = self
            .showing()
            .filter(|notification| {
                notification.countdown.expiry_at(now) == CountdownExpiry::Elapsed
            })
            .map(|notification| notification.id.clone())
            .collect();
        self.close_all(expired, CloseReason::Expired, config)
    }

    pub(super) fn sync_countdowns(&mut self, now: Instant) {
        let hovered = self.hovered.clone();
        self.live.iter_mut().for_each(|notification| {
            let held = hovered == HoveredToast::Hovered(notification.id.clone())
                || !notification.reply_draft.is_empty();
            notification.countdown = if held {
                notification.countdown.paused(now)
            } else {
                notification.countdown.resumed(now)
            };
        });
    }

    pub(super) fn withdraw_showing(
        &mut self,
        candidates: impl IntoIterator<Item = ToastId>,
        pace: ExitPace,
        config: &Config,
    ) -> Vec<ToastId> {
        let closing: Vec<ToastId> = candidates
            .into_iter()
            .filter(|id| self.showing().any(|toast| toast.id == *id))
            .collect();
        self.live
            .iter_mut()
            .filter(|toast| closing.contains(&toast.id))
            .for_each(|toast| toast.withdraw(pace, config));
        self.drop_undrawn_withdrawn();
        self.prune_hover();
        closing
    }

    pub(super) fn close_all(
        &mut self,
        candidates: impl IntoIterator<Item = ToastId>,
        reason: CloseReason,
        config: &Config,
    ) -> Task<Routed> {
        let closed = self.withdraw_showing(candidates, reason.into(), config);
        self.emit_in_order(closed_signals(closed, reason))
    }

    fn prune_hover(&mut self) {
        if let HoveredToast::Hovered(id) = &self.hovered
            && !self.showing().any(|toast| toast.id == *id)
        {
            self.hovered = HoveredToast::Unhovered;
        }
    }

    pub(super) fn emit_in_order(&self, outbound: Vec<Outbound>) -> Task<Routed> {
        emit_signals_in_order(&self.signal_connection, outbound)
    }

    pub(super) fn reposition(&mut self, placement: &Placement, config: &Config) {
        let settings = self.settings;
        self.live.iter_mut().for_each(|notif| {
            notif.place = placement_for(notif.place.window, placement, settings, config);
        });
        self.drop_undrawn_withdrawn();
    }

    fn drop_undrawn_withdrawn(&mut self) {
        self.live.retain(|toast| {
            toast.presence == ToastPresence::Shown || toast.place.assigned_output().is_some()
        });
    }
}

pub(super) fn emit_signals_in_order<Routed: Send + 'static>(
    signal_connection: &SignalConnection,
    outbound: Vec<Outbound>,
) -> Task<Routed> {
    match signal_connection {
        SignalConnection::Connected(signals) if !outbound.is_empty() => Task::future(
            stream::iter(outbound)
                .map(Ok)
                .forward(notification_signal_sink(signals.clone())),
        )
        .discard(),
        _ => Task::none(),
    }
}
