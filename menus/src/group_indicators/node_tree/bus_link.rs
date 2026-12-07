use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::{DesktopBusLink, DesktopBuses, ScopeBus},
    systemd_units_journal::SystemdUnitScope,
};

use super::NodeStateMessage;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum BusLink<Bus> {
    #[default]
    Disconnected,
    Connected(Bus),
}

impl<Bus: for<'buses> From<&'buses DesktopBuses>> From<&DesktopBusLink> for BusLink<Bus> {
    fn from(link: &DesktopBusLink) -> Self {
        match link {
            DesktopBusLink::Connected(buses) => BusLink::Connected(Bus::from(buses)),
            DesktopBusLink::Disconnected => BusLink::Disconnected,
        }
    }
}

impl<Bus: for<'buses> From<&'buses DesktopBuses>> BusLink<Bus> {
    pub fn adopt(&mut self, message: &NodeStateMessage) {
        if let NodeStateMessage::Buses(link) = message {
            *self = BusLink::from(link);
        }
    }
}

impl BusLink<ScopeBus> {
    #[must_use]
    pub fn for_scope(scope: SystemdUnitScope, link: &DesktopBusLink) -> Self {
        match link {
            DesktopBusLink::Connected(buses) => BusLink::Connected(scope.scope_bus(buses)),
            DesktopBusLink::Disconnected => BusLink::Disconnected,
        }
    }

    pub fn adopt_for_scope(&mut self, scope: SystemdUnitScope, message: &NodeStateMessage) {
        if let NodeStateMessage::Buses(link) = message {
            *self = BusLink::for_scope(scope, link);
        }
    }
}

impl<Bus: Clone> BusLink<Bus> {
    #[must_use]
    pub fn map<Mapped>(&self, convert: impl FnOnce(Bus) -> Mapped) -> BusLink<Mapped> {
        match self {
            BusLink::Connected(bus) => BusLink::Connected(convert(bus.clone())),
            BusLink::Disconnected => BusLink::Disconnected,
        }
    }
}
