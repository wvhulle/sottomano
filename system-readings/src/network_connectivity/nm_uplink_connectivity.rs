use futures::{StreamExt, stream::FusedStream};

use crate::{
    PushedSource, Source,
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

impl Source for UplinkConnectivity {
    type SourceError = BusReadError;
    type SourceInputs = SystemBus;

    const NAME: &'static str = "Connectivity";
}

impl PushedSource for UplinkConnectivity {
    fn pushed_values(
        system_bus: SystemBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        nm_samples(
            system_bus.connection,
            network_manager_proxies::CONNECTIVITY_PROPERTIES,
            network_manager_proxies::manager_connectivity,
        )
        .map(|sample| sample.map(|connectivity| Self { connectivity }))
        .fuse()
    }
}
