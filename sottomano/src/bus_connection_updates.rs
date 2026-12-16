use iced::Task;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusConnectionChange, BusLink, NodeStateMessage,
};
use sottomano_surfaces::{
    background_runtime::background_work::logged_failure_task,
    notification_toasts::ongoing_toast::OngoingKey,
};
use sottomano_system_commands::login_session_presence::logind_session_commands::SystemServiceAction;
use sottomano_system_readings::system_protocol_clients::{
    bus_connection_lifecycle::{BusConnectionLoss, BusDaemonUnit, BusEvent, MessageBus},
    dbus_desktop_buses::{SessionBus, SystemBus},
};

use crate::{desktop_shell::DesktopShell, shell_message::Message};

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn follow_session_bus(&mut self, event: BusEvent<SessionBus>) -> Task<Message> {
        self.session_bus = BusLink::from(event);
        let report = self.report_bus_link(MessageBus::Session, &self.session_bus.clone());
        let shared = self.update_panel_menus(PanelMenusMessage::Shared(
            NodeStateMessage::BusConnectionChanged(BusConnectionChange::Session(
                self.session_bus.clone(),
            )),
        ));
        Task::batch([report, shared])
    }

    pub(crate) fn follow_system_bus(&mut self, event: BusEvent<SystemBus>) -> Task<Message> {
        self.system_bus = BusLink::from(event);
        let report = self.report_bus_link(MessageBus::System, &self.system_bus.clone());
        let shared = self.update_panel_menus(PanelMenusMessage::Shared(
            NodeStateMessage::BusConnectionChanged(BusConnectionChange::System(
                self.system_bus.clone(),
            )),
        ));
        Task::batch([report, shared])
    }

    pub(crate) fn reconnect_bus(&mut self, bus: MessageBus) -> Task<Message> {
        match bus {
            MessageBus::Session => {
                if let BusLink::ConnectionLost(_) = self.session_bus {
                    self.session_bus = BusLink::Connecting;
                }
            }
            MessageBus::System => {
                if let BusLink::ConnectionLost(_) = self.system_bus {
                    self.system_bus = BusLink::Connecting;
                }
            }
        }
        Task::none()
    }

    fn report_bus_link<Bus>(&mut self, bus: MessageBus, link: &BusLink<Bus>) -> Task<Message> {
        match link {
            BusLink::Connecting => Task::none(),
            BusLink::Connected(_) => self
                .notifications
                .withdraw_ongoing(
                    &OngoingKey::BusConnection(bus),
                    &self.config,
                    self.clock.instant,
                )
                .map(Message::from),
            BusLink::ConnectionLost(loss) => {
                log_connection_loss(bus, loss);
                let lost_toast =
                    self.notifications
                        .bus_connection_lost_toast(bus, loss, self.clock.wall);
                self.admit_toast(lost_toast)
            }
        }
    }
}

fn log_connection_loss(bus: MessageBus, loss: &BusConnectionLoss) {
    match loss {
        BusConnectionLoss::ConnectFailed(connect_failure) => {
            tracing::error!(bus = %bus, error = %connect_failure, "message bus connect failed");
        }
        BusConnectionLoss::DroppedByDaemon {
            unique_name,
            daemon_unit: BusDaemonUnit::Systemd(daemon_unit),
        } => {
            tracing::error!(
                bus = %bus,
                unique_name = %unique_name,
                daemon_unit = %daemon_unit,
                inspect = %format!("journalctl -b -u {daemon_unit}"),
                "message bus connection dropped by the bus daemon"
            );
        }
        BusConnectionLoss::DroppedByDaemon {
            unique_name,
            daemon_unit: BusDaemonUnit::Unmanaged,
        } => {
            tracing::error!(
                bus = %bus,
                unique_name = %unique_name,
                "message bus connection dropped by the bus daemon"
            );
        }
    }
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn perform_system_service_action(
        &self,
        service_action: SystemServiceAction,
    ) -> Task<Message> {
        let BusLink::Connected(system_bus) = &self.system_bus else {
            tracing::warn!(action = ?service_action, "system bus not connected, action skipped");
            return Task::none();
        };
        logged_failure_task(
            format!("session action {service_action:?}"),
            service_action.perform(system_bus.clone()),
        )
    }
}
