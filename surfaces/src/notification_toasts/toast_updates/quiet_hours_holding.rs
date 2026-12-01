use std::mem;

use iced::Task;
use sottomano_system_readings::{
    desktop_notifications::{
        notification_data::{NotificationData, Outbound, close_reason},
        spec_hints::Persistence,
    },
    desktop_windows_apps::{
        terminal_emulator_windows::WindowProcesses, window_edge_placement::Placement,
    },
};
use sottomano_toml_config::Config;

use super::{
    super::{
        NotificationLayer, SignalConnection, ToastAdmission,
        toast_lifecycle::{BodyClick, EventSource, ToastContent, ToastKind},
    },
    emit_signals_in_order,
};
use crate::{
    background_runtime::clock::Clock,
    notification_toasts::{ToastLayerHost, toast_preferences::QuietPhase},
};

impl<Routed: ToastLayerHost> NotificationLayer<Routed> {
    pub(super) fn change_quiet_phase(
        &mut self,
        quiet_phase: QuietPhase,
        placement: &Placement,
        window_processes: &WindowProcesses,
        config: &Config,
        clock: Clock,
    ) -> Task<Routed> {
        match quiet_phase {
            QuietPhase::Active => {
                if let ToastAdmission::Showing = self.admission {
                    self.admission = ToastAdmission::HoldingForQuietHours { held: Vec::new() };
                }
                Task::none()
            }
            QuietPhase::Inactive => {
                match mem::replace(&mut self.admission, ToastAdmission::Showing) {
                    ToastAdmission::Showing => Task::none(),
                    ToastAdmission::HoldingForQuietHours { held } => {
                        Task::batch(held.into_iter().map(|data| {
                            self.show(
                                ToastContent {
                                    data,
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
                            )
                        }))
                    }
                }
            }
        }
    }

    pub(super) fn drop_held(&mut self, id: u32) -> Task<Routed> {
        let ToastAdmission::HoldingForQuietHours { held } = &mut self.admission else {
            return Task::none();
        };
        let held_before = held.len();
        held.retain(|held_data| held_data.id != id);
        if held.len() == held_before {
            return Task::none();
        }
        self.emit_in_order(vec![Outbound::Closed {
            id,
            reason: close_reason::CLOSED_BY_CALL,
        }])
    }
}

pub(super) fn hold_while_quiet<Routed: Send + 'static>(
    held: &mut Vec<NotificationData>,
    signal_connection: &SignalConnection,
    toast: ToastContent<Routed>,
) -> Task<Routed> {
    if !matches!(
        toast.kind,
        ToastKind::Event {
            source: EventSource::DbusClient,
            ..
        }
    ) {
        return Task::none();
    }
    match toast.data.persistence {
        Persistence::Transient => emit_signals_in_order(
            signal_connection,
            vec![Outbound::Closed {
                id: toast.data.id,
                reason: close_reason::EXPIRED,
            }],
        ),
        Persistence::Retained => {
            held.retain(|held_data| held_data.id != toast.data.id);
            held.push(toast.data);
            Task::none()
        }
    }
}
