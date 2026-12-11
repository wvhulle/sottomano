mod command_finished_toasts;
mod quiet_hours_holding;
mod shell_failure_toasts;
mod shell_notice_serving;
mod toast_action_invocation;
mod toast_lifecycle_updates;
mod toast_preference_updates;
mod widget_toast_serving;

use corredo::transitions::MotionState;
use iced::{
    Task,
    futures::{StreamExt, stream},
    time::Instant,
    window::Id,
};
use quiet_hours_holding::hold_while_quiet;
use sottomano_app_integration::terminal::WindowProcesses;
use sottomano_system_commands::desktop_notifications::{
    alert_sound_policy::ToastSlot, freedesktop_notification_signals::notification_signal_sink,
};
use sottomano_system_readings::{
    desktop_notifications::notification_data::{
        FocusedWindowPolicy, Outbound, Residency, SenderBusBinding, close_reason,
    },
    desktop_windows_apps::window_edge_placement::Placement,
    login_session_presence::sender_login_origin::SenderLoginOrigin,
};
use sottomano_toml_config::Config;
use toast_action_invocation::DesktopWindows;

use super::{
    DEFAULT_ACTION, HoveredToast, NotificationLayer, SignalConnection, ToastAdmission,
    toast_card::toast_card_icons::{self, CardIcons},
    toast_chimes::{Chime, arrival_chime, ring_chime},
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
        toast_lifecycle::{FadeState, ToastSender, toast_countdown::CountdownExpiry},
        toast_messages::{NotificationMessage, ToastActivationMessage},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StoppedChangeWatch {
    ConfigFile,
    FirefoxProfile,
}

impl StoppedChangeWatch {
    const fn stale_consequence(self) -> &'static str {
        match self {
            StoppedChangeWatch::ConfigFile => {
                "Edits to the config file are not picked up until the shell restarts."
            }
            StoppedChangeWatch::FirefoxProfile => {
                "Firefox favicons stop refreshing until the shell restarts."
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
            NotificationMessage::Served(data) => self.admit(
                ToastContent {
                    data: *data,
                    kind: ToastKind::Event {
                        at: clock.wall,
                        source: EventSource::DbusClient,
                    },
                    body_click: BodyClick::DbusDefaultAction,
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
                clock,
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
        };
        Task::batch([handled, self.release_orphaned_keyboard()])
    }

    fn update_activation(
        &mut self,
        message: ToastActivationMessage,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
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
                clock.instant,
                toast_surface_on,
            ),
            ToastActivationMessage::ActionClicked { id, key } => self.activate_action(
                id,
                &key,
                desktop_windows,
                config,
                clock.instant,
                toast_surface_on,
            ),
            ToastActivationMessage::DefaultActivated { id, token } => {
                self.invoke_default(id, token, config, clock.instant)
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
            return self.emit_in_order(vec![Outbound::Closed {
                id: toast.data.id,
                reason: close_reason::DISMISSED,
            }]);
        }
        match (&mut self.admission, &toast.data.sender_binding) {
            (ToastAdmission::Showing, _) => {
                self.show(toast, placement, window_processes, config, clock)
            }
            (
                ToastAdmission::HoldingForQuietHours { .. },
                SenderBusBinding::ClosesWithSender(_),
            ) => self.emit_in_order(vec![Outbound::Closed {
                id: toast.data.id,
                reason: close_reason::DISMISSED,
            }]),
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
        let id = data.id;
        let window = ToastWindow::resolve(data, placement, window_processes);
        if data.focused_window == FocusedWindowPolicy::Skip
            && window.focus_within(placement) == AnchoredWindowFocus::Focused
        {
            return self.emit_in_order(vec![Outbound::Closed {
                id,
                reason: close_reason::DISMISSED,
            }]);
        }
        let mut tasks = Vec::new();
        if let Some(window) = delegated_sender_window(data, placement, window_processes) {
            let superseded: Vec<u32> = self
                .showing()
                .filter(|shown| shown.data.id != id)
                .filter(|shown| shown.place.window == ToastWindow::Anchored(window))
                .filter(|shown| shown.data.app_name == data.app_name)
                .map(|shown| shown.data.id)
                .collect();
            tasks.push(self.close_all(superseded, close_reason::UNDEFINED, config, clock.instant));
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
        let stacked_predecessors = self.stacked_predecessors(data);
        let toast_slot = self
            .showing()
            .filter(|shown| shown.data.id == id || stacked_predecessors.contains(&shown.data.id))
            .map(|shown| shown.data.severity)
            .max()
            .map_or(ToastSlot::Vacant, |shown_severity| ToastSlot::Occupied {
                shown_severity,
            });
        let chime = arrival_chime(data, toast_slot, settings.alert_sound);
        tasks.push(self.close_all(
            stacked_predecessors,
            close_reason::UNDEFINED,
            config,
            clock.instant,
        ));
        let shown = self.live.iter_mut().find(|live_notification| {
            live_notification.data.id == id && live_notification.presence() == ToastPresence::Shown
        });
        if let Some(shown) = shown {
            shown.replace_content(toast, icons, countdown, place);
            match shown.motion(now) {
                MotionState::Settled => {
                    tasks.push(ring_chime(chime, &config.notification_toasts.sound_theme));
                }
                MotionState::Moving => {
                    if let Chime::Awaiting(_) = chime {
                        shown.chime = chime;
                    }
                }
            }
        } else {
            self.live
                .retain(|live_notification| live_notification.data.id != id);
            let seq = self.next_seq;
            self.next_seq += 1;
            self.live.push(Notification::appearing(
                toast,
                CardStart {
                    icons,
                    countdown,
                    chime,
                },
                seq,
                place,
                config,
                now,
            ));
        }
        self.sync_countdowns(now);
        Task::batch(tasks)
    }

    pub fn on_compositor_changed(
        &mut self,
        placement: &Placement,
        config: &Config,
        now: Instant,
    ) -> Task<Routed> {
        let stale: Vec<u32> = self
            .showing()
            .filter(|notif| {
                let window = notif.place.window;
                let window_owned = notif
                    .data
                    .actions
                    .iter()
                    .all(|action| matches!(action.key.as_str(), "move" | "quit"));
                window != ToastWindow::Unanchored
                    && window_owned
                    && window.open_in(placement).is_none()
            })
            .map(|notif| notif.data.id)
            .collect();
        let returned_to: Vec<u32> = self
            .showing()
            .filter(|notif| notif.data.residency == Residency::Transient)
            .filter(|notif| notif.place.window_focus != AnchoredWindowFocus::Focused)
            .filter(|notif| {
                notif.place.window.focus_within(placement) == AnchoredWindowFocus::Focused
            })
            .map(|notif| notif.data.id)
            .collect();
        let closed = self.close_all(stale, close_reason::UNDEFINED, config, now);
        let dismissed = self.close_all(returned_to, close_reason::DISMISSED, config, now);
        self.reposition(placement, config);
        Task::batch([closed, dismissed, self.release_orphaned_keyboard()])
    }

    pub fn prune(&mut self, now: Instant) {
        self.live
            .retain(|toast| toast.fade_state(now) == FadeState::Visible);
    }

    pub(super) fn expire(&mut self, config: &Config, now: Instant) -> Task<Routed> {
        let expired: Vec<u32> = self
            .showing()
            .filter(|notification| {
                notification.countdown.expiry_at(now) == CountdownExpiry::Elapsed
            })
            .map(|notification| notification.data.id)
            .collect();
        let closed = self.close_all(expired, close_reason::EXPIRED, config, now);
        self.prune(now);
        closed
    }

    pub(super) fn sync_countdowns(&mut self, now: Instant) {
        let hovered = self.hovered;
        self.live.iter_mut().for_each(|notification| {
            let held = hovered == HoveredToast::Hovered(notification.data.id)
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
        candidates: impl IntoIterator<Item = u32>,
        pace: ExitPace,
        config: &Config,
        now: Instant,
    ) -> Vec<u32> {
        let closing: Vec<u32> = candidates
            .into_iter()
            .filter(|id| self.showing().any(|toast| toast.data.id == *id))
            .collect();
        self.live
            .iter_mut()
            .filter(|toast| closing.contains(&toast.data.id))
            .for_each(|toast| toast.withdraw(now, pace, config));
        self.prune_hover();
        closing
    }

    pub(super) fn close_all(
        &mut self,
        candidates: impl IntoIterator<Item = u32>,
        reason: u32,
        config: &Config,
        now: Instant,
    ) -> Task<Routed> {
        let closed = self
            .withdraw_showing(candidates, reason.into(), config, now)
            .into_iter()
            .filter(|id| self.toast_sender_by_id(*id) == Some(ToastSender::DbusClient))
            .map(|id| Outbound::Closed { id, reason })
            .collect();
        self.emit_in_order(closed)
    }

    fn prune_hover(&mut self) {
        if let HoveredToast::Hovered(id) = self.hovered
            && !self.showing().any(|toast| toast.data.id == id)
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
