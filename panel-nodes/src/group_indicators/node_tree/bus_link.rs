use iced::Subscription;
use sottomano_system_readings::{
    system_protocol_clients::{
        bus_connection_lifecycle::{BusConnectionLoss, BusEvent},
        dbus_desktop_buses::{ScopeBus, SessionBus, SystemBus},
    },
    systemd_units_journal::SystemdUnitScope,
};

use super::NodeStateMessage;

#[derive(Debug, Clone, Default)]
pub enum BusLink<Bus> {
    #[default]
    Connecting,
    Connected(Bus),
    ConnectionLost(BusConnectionLoss),
}

impl<Bus> From<BusEvent<Bus>> for BusLink<Bus> {
    fn from(event: BusEvent<Bus>) -> Self {
        match event {
            BusEvent::Connected(bus) => BusLink::Connected(bus),
            BusEvent::ConnectionLost(loss) => BusLink::ConnectionLost(loss),
        }
    }
}

#[derive(Debug, Clone)]
pub enum BusConnectionChange {
    Session(BusLink<SessionBus>),
    System(BusLink<SystemBus>),
}

impl BusLink<SessionBus> {
    pub fn adopt(&mut self, message: &NodeStateMessage) {
        if let NodeStateMessage::BusConnectionChanged(BusConnectionChange::Session(link)) = message
        {
            *self = link.clone();
        }
    }
}

impl BusLink<SystemBus> {
    pub fn adopt(&mut self, message: &NodeStateMessage) {
        if let NodeStateMessage::BusConnectionChanged(BusConnectionChange::System(link)) = message {
            *self = link.clone();
        }
    }
}

impl BusLink<ScopeBus> {
    pub fn adopt_for_scope(&mut self, scope: SystemdUnitScope, message: &NodeStateMessage) {
        let NodeStateMessage::BusConnectionChanged(change) = message else {
            return;
        };
        match change {
            BusConnectionChange::Session(link) if scope == SystemdUnitScope::UserSession => {
                *self = link.clone().into_scope(ScopeBus::UserSession);
            }
            BusConnectionChange::System(link) if scope == SystemdUnitScope::SystemWide => {
                *self = link.clone().into_scope(ScopeBus::SystemWide);
            }
            BusConnectionChange::Session(_) | BusConnectionChange::System(_) => {}
        }
    }

    #[must_use]
    pub fn serving_scope(
        scope: SystemdUnitScope,
        session_bus: &BusLink<SessionBus>,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        match scope {
            SystemdUnitScope::UserSession => session_bus.clone().into_scope(ScopeBus::UserSession),
            SystemdUnitScope::SystemWide => system_bus.clone().into_scope(ScopeBus::SystemWide),
        }
    }
}

impl<Bus> BusLink<Bus> {
    pub fn into_scope(self, scoped: fn(Bus) -> ScopeBus) -> BusLink<ScopeBus> {
        match self {
            BusLink::Connecting => BusLink::Connecting,
            BusLink::Connected(bus) => BusLink::Connected(scoped(bus)),
            BusLink::ConnectionLost(loss) => BusLink::ConnectionLost(loss),
        }
    }
}

impl<Bus: Clone> BusLink<Bus> {
    pub fn subscription<Message>(
        &self,
        subscribe: impl FnOnce(Bus) -> Subscription<Message>,
    ) -> Subscription<Message> {
        match self {
            BusLink::Connected(bus) => subscribe(bus.clone()),
            BusLink::Connecting | BusLink::ConnectionLost(_) => Subscription::none(),
        }
    }
}
