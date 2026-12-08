use std::hash::Hash;

use iced::Subscription;
use sottomano_surfaces::background_runtime::background_work::snapshot_subscription;
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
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

impl<Bus: Clone> BusLink<Bus> {
    pub fn snapshot_subscription<Source: SnapshotSource>(
        &self,
        bus_inputs: fn(Bus) -> Source::StreamInputs,
    ) -> Subscription<SnapshotFetch<Source>> {
        match self {
            BusLink::Connected(bus) => snapshot_subscription::<Source>(bus_inputs(bus.clone())),
            BusLink::Disconnected => Subscription::none(),
        }
    }

    pub fn keyed_snapshot_subscription<Source, Key>(
        &self,
        key: Key,
        bus_inputs: fn(Bus, Key) -> Source::StreamInputs,
    ) -> Subscription<(Key, SnapshotFetch<Source>)>
    where
        Source: SnapshotSource,
        Key: Clone + Hash + Send + Sync + 'static,
    {
        match self {
            BusLink::Connected(bus) => {
                snapshot_subscription::<Source>(bus_inputs(bus.clone(), key.clone())).with(key)
            }
            BusLink::Disconnected => Subscription::none(),
        }
    }
}
