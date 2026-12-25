use futures::{Stream, StreamExt, TryFutureExt, TryStreamExt};

use super::TunnelAddress;
use crate::{
    ReadCadence, Source,
    network_connectivity::network_manager_proxies,
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure},
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus},
};

#[derive(Debug, Clone, Hash)]
pub struct TunnelAddressSource {
    pub system_bus: SystemBus,
    pub tunnel_name: String,
}

impl Source for TunnelAddressSource {
    type Value = TunnelAddress;
    type SourceError = BusReadError;

    const NAME: &'static str = "Tunnel address";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<TunnelAddress, Self::SourceError>> + Send + 'static {
        let watched = self;
        address_changes(watched).try_flatten_stream().fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn address_changes(
    watched: TunnelAddressSource,
) -> Result<impl Stream<Item = Result<TunnelAddress, BusReadError>> + Send, BusReadError> {
    let addressing =
        network_manager_proxies::changes(&watched.system_bus.connection, ADDRESSING_PROPERTIES)
            .await
            .map_err(ChangeWatchFailure::from)?
            .map_err(ChangeWatchFailure::from);
    Ok(addressing.triggered_rereads(move || {
        let TunnelAddressSource {
            system_bus,
            tunnel_name,
        } = watched.clone();
        async move { interface_address(&system_bus, &tunnel_name).await }
    }))
}

const ADDRESSING_PROPERTIES: &[&str] = &[
    network_manager_proxies::DEVICE_PROPERTIES,
    network_manager_proxies::IP4_CONFIG_PROPERTIES,
];

async fn interface_address(
    system_bus: &SystemBus,
    tunnel_name: &str,
) -> Result<TunnelAddress, BusReadError> {
    let tunnel_device = network_manager_proxies::devices(&system_bus.connection)
        .await?
        .into_iter()
        .find(|device| device.interface == tunnel_name);
    let Some(tunnel_device) = tunnel_device else {
        return Ok(TunnelAddress::Unassigned);
    };
    let address =
        network_manager_proxies::ip4_address(&system_bus.connection, &tunnel_device).await?;
    Ok(
        address.map_or(TunnelAddress::Unassigned, |prefixed_address| {
            TunnelAddress::Assigned(prefixed_address.to_string())
        }),
    )
}
