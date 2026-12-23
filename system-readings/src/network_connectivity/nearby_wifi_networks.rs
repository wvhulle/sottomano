use std::collections::HashMap;

use futures::{Stream, StreamExt, TryStreamExt, stream, try_join};
use zbus::{Connection, OwnedObjectPath};

use crate::{
    ReadCadence, Source,
    backing_service_availability::Availability,
    network_connectivity::{
        network_manager_proxies::{self, ApInfo, DeviceInfo, NetworkName, WirelessProfile},
        nm_samples,
    },
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SystemBus, name_owned},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleNetwork {
    pub ssid: String,
    pub signal: i64,
    pub security: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownNetwork {
    pub settings_connection: OwnedObjectPath,
    pub profile_name: String,
    pub visible: VisibleNetwork,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdapterNearbyNetworks {
    pub device: String,
    pub known: Vec<KnownNetwork>,
    pub unknown: Vec<VisibleNetwork>,
}

#[derive(Debug, Clone)]
pub struct NearbyWifiNetworks {
    pub adapters: Vec<AdapterNearbyNetworks>,
}

impl NearbyWifiNetworks {
    #[must_use]
    pub fn adapter_networks(&self, adapter_device: &str) -> Option<&AdapterNearbyNetworks> {
        self.adapters
            .iter()
            .find(|adapter_networks| adapter_networks.device == adapter_device)
    }
}

fn strongest_network_per_ssid(access_points: Vec<ApInfo>) -> Vec<VisibleNetwork> {
    let mut strongest_by_ssid: HashMap<String, VisibleNetwork> = HashMap::new();
    access_points
        .into_iter()
        .filter_map(|access_point| match access_point.ssid {
            NetworkName::Broadcast(ssid) => Some(VisibleNetwork {
                ssid,
                signal: access_point.signal,
                security: access_point.security,
            }),
            NetworkName::Hidden => None,
        })
        .for_each(|visible_network| {
            strongest_by_ssid
                .entry(visible_network.ssid.clone())
                .and_modify(|strongest| {
                    if visible_network.signal > strongest.signal {
                        *strongest = visible_network.clone();
                    }
                })
                .or_insert(visible_network);
        });
    let mut visible_networks: Vec<VisibleNetwork> = strongest_by_ssid.into_values().collect();
    visible_networks.sort_by(|left, right| {
        right
            .signal
            .cmp(&left.signal)
            .then_with(|| left.ssid.cmp(&right.ssid))
    });
    visible_networks
}

fn split_known_networks(
    device: String,
    access_points: Vec<ApInfo>,
    profiles: &[WirelessProfile],
) -> AdapterNearbyNetworks {
    let (known, unknown) = strongest_network_per_ssid(access_points).into_iter().fold(
        (Vec::new(), Vec::new()),
        |(mut known, mut unknown), visible_network| {
            match profiles
                .iter()
                .find(|profile| profile.ssid == visible_network.ssid)
            {
                Some(profile) => known.push(KnownNetwork {
                    settings_connection: profile.settings_connection.clone(),
                    profile_name: profile.profile_name.clone(),
                    visible: visible_network,
                }),
                None => unknown.push(visible_network),
            }
            (known, unknown)
        },
    );
    AdapterNearbyNetworks {
        device,
        known,
        unknown,
    }
}

async fn adapter_nearby_networks(
    connection: &Connection,
    device: DeviceInfo,
) -> zbus::Result<AdapterNearbyNetworks> {
    let (access_points, profiles) = try_join!(
        network_manager_proxies::visible_access_points(connection, &device),
        network_manager_proxies::available_wireless_profiles(connection, &device)
    )?;
    Ok(split_known_networks(
        device.interface,
        access_points,
        &profiles,
    ))
}

async fn read_nearby_networks(connection: Connection) -> Result<NearbyWifiNetworks, BusReadError> {
    let devices = network_manager_proxies::devices_of_kind(
        &connection,
        network_manager_proxies::DeviceKind::Wifi,
    )
    .await?;
    let adapters = stream::iter(devices)
        .map(|device| adapter_nearby_networks(&connection, device))
        .buffered(network_manager_proxies::BUS_OBJECT_READS_IN_FLIGHT)
        .try_collect::<Vec<_>>()
        .await?;
    Ok(NearbyWifiNetworks { adapters })
}

#[derive(Debug, Clone, Hash)]
pub struct NearbyWifiNetworksSource {
    pub system_bus: SystemBus,
}

impl Source for NearbyWifiNetworksSource {
    type Value = NearbyWifiNetworks;
    type SourceError = BusReadError;

    const NAME: &'static str = "nearby Wi-Fi networks";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        let system = system_bus.connection;
        name_owned(system.clone(), network_manager_proxies::SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<NearbyWifiNetworks, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        let system = system_bus.connection;
        nm_samples(
            system.clone(),
            &[
                network_manager_proxies::DEVICE_PROPERTIES,
                network_manager_proxies::WIRELESS_PROPERTIES,
                network_manager_proxies::SETTINGS_PROPERTIES,
            ],
            read_nearby_networks,
        )
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
