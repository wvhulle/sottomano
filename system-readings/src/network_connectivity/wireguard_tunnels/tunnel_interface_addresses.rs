use futures::{Stream, StreamExt, TryFutureExt, TryStreamExt};
use serde_json::Value as Json;

use super::TunnelAddress;
use crate::{
    ReadCadence, Source,
    network_connectivity::network_manager_proxies,
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure},
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        shell_command_output::{self, WatchedCommandError},
    },
};

#[derive(Debug, Clone, Hash)]
pub struct TunnelAddressSource {
    pub system_bus: SystemBus,
    pub tunnel_name: String,
}

impl Source for TunnelAddressSource {
    type Value = TunnelAddress;
    type SourceError = WatchedCommandError;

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
) -> Result<
    impl Stream<Item = Result<TunnelAddress, WatchedCommandError>> + Send,
    WatchedCommandError,
> {
    let addressing =
        network_manager_proxies::changes(&watched.system_bus.connection, ADDRESSING_PROPERTIES)
            .await
            .map_err(ChangeWatchFailure::from)?
            .map_err(ChangeWatchFailure::from);
    Ok(addressing.triggered_rereads(move || {
        let tunnel = watched.tunnel_name.clone();
        async move { Ok(interface_ip(&tunnel).await) }
    }))
}

const ADDRESSING_PROPERTIES: &[&str] = &[
    network_manager_proxies::DEVICE_PROPERTIES,
    network_manager_proxies::IP4_CONFIG_PROPERTIES,
];

async fn interface_ip(iface: &str) -> TunnelAddress {
    let Ok(address_listing) =
        shell_command_output::output("ip", &["-j", "-4", "addr", "show", iface])
            .await
            .inspect_err(|listing_error| {
                tracing::debug!(%iface, error = %listing_error, "wireguard: cannot list addresses");
            })
    else {
        return TunnelAddress::Unassigned;
    };
    serde_json::from_str::<Json>(&address_listing)
        .inspect_err(|parse_failure| {
            tracing::warn!(%iface, error = %parse_failure, "wireguard: invalid address listing");
        })
        .ok()
        .and_then(|json| {
            let entry = json.as_array()?.first()?;
            let addr = entry.get("addr_info")?.as_array()?.first()?;
            let local = addr.get("local")?.as_str()?;
            let prefix = addr.get("prefixlen").and_then(Json::as_u64).unwrap_or(32);
            Some(format!("{local}/{prefix}"))
        })
        .map_or(TunnelAddress::Unassigned, TunnelAddress::Assigned)
}
