use futures::{Stream, StreamExt};

use crate::{
    ReadCadence, Source,
    network_connectivity::{
        network_manager_proxies::{self, Connectivity},
        nm_samples,
    },
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UplinkConnectivity {
    pub connectivity: Connectivity,
}

#[derive(Debug, Clone, Hash)]
pub struct UplinkConnectivitySource {
    pub system_bus: SystemBus,
}

impl Source for UplinkConnectivitySource {
    type Value = UplinkConnectivity;
    type SourceError = BusReadError;

    const NAME: &'static str = "Connectivity";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<UplinkConnectivity, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        nm_samples(
            system_bus.connection,
            network_manager_proxies::CONNECTIVITY_PROPERTIES,
            network_manager_proxies::manager_connectivity,
        )
        .map(|sample| sample.map(|connectivity| UplinkConnectivity { connectivity }))
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
