use std::mem;

use iced::Task;
use sottomano_system_readings::{
    desktop_notifications::{
        notification_data::{CloseReason, Outbound},
        spec_hints::Persistence,
    },
    desktop_windows_apps::{terminal_pairing::WindowProcesses, window_edge_placement::Placement},
};
use sottomano_toml_config::Config;

use super::{
    super::{
        HeldNotification, NotificationLayer, SignalConnection, ToastAdmission,
        toast_lifecycle::{BodyClick, EventSource, ToastContent, ToastKind},
    },
    emit_signals_in_order,
};
use crate::{
    background_runtime::clock::Clock,
    notification_toasts::{
        ToastLayerHost,
        toast_identity::{ToastId, closed_signals},
        toast_preferences::QuietPhase,
    },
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
                        Task::batch(held.into_iter().map(|HeldNotification { id, data }| {
                            self.show(
                                ToastContent {
                                    id: ToastId::Bus(id),
                                    data,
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
                            )
                        }))
                    }
                }
            }
        }
    }

    pub(super) fn drop_held(&mut self, id: &ToastId) -> Task<Routed> {
        let ToastAdmission::HoldingForQuietHours { held } = &mut self.admission else {
            return Task::none();
        };
        let held_before = held.len();
        held.retain(|held_notification| ToastId::Bus(held_notification.id) != *id);
        if held.len() == held_before {
            return Task::none();
        }
        self.emit_in_order(closed_signals([id.clone()], CloseReason::ClosedByCall))
    }
}

pub(super) fn hold_while_quiet<Routed: Send + 'static>(
    held: &mut Vec<HeldNotification>,
    signal_connection: &SignalConnection,
    toast: ToastContent<Routed>,
) -> Task<Routed> {
    let ToastId::Bus(id) = toast.id else {
        return Task::none();
    };
    match toast.data.persistence {
        Persistence::Transient => emit_signals_in_order(
            signal_connection,
            vec![Outbound::Closed {
                id,
                reason: CloseReason::Expired,
            }],
        ),
        Persistence::Retained => {
            held.retain(|held_notification| held_notification.id != id);
            held.push(HeldNotification {
                id,
                data: toast.data,
            });
            Task::none()
        }
    }
}
