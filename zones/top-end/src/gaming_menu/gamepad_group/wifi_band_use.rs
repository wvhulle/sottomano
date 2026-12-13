use std::sync::Arc;

use sottomano_system_readings::{
    Source,
    network_connectivity::{
        ethernet_connection::Ethernet,
        network_manager_proxies::NetworkName,
        wifi_connection::{AccessPointAssociation, Wifi},
    },
};
use uom::si::f64::Frequency;

use crate::gaming_menu::gamepad_group::{
    GamepadState, WiredFallback,
    controller_link::{WifiBand, wifi_band},
};

#[derive(Debug, Clone, Default, PartialEq)]
pub enum WifiBandUse {
    #[default]
    ClearOfBluetooth,
    SharingBluetoothBand {
        network_name: String,
        frequency: Frequency,
    },
}

impl From<&Wifi> for WifiBandUse {
    fn from(wifi: &Wifi) -> Self {
        wifi.adapters
            .iter()
            .filter_map(|adapter| match &adapter.link {
                AccessPointAssociation::Associated(link) => Some(link),
                AccessPointAssociation::Unassociated => None,
            })
            .fold(WifiBandUse::ClearOfBluetooth, |band_use, link| {
                match (band_use, wifi_band(link.frequency)) {
                    (WifiBandUse::ClearOfBluetooth, WifiBand::SharedWithBluetooth) => {
                        WifiBandUse::SharingBluetoothBand {
                            network_name: match &link.ssid {
                                NetworkName::Broadcast(ssid) => ssid.clone(),
                                NetworkName::Hidden => "hidden network".to_owned(),
                            },
                            frequency: link.frequency,
                        }
                    }
                    (band_use, _) => band_use,
                }
            })
    }
}

impl GamepadState {
    pub(super) fn receive_wifi_delivery(
        &mut self,
        delivery: Result<Arc<Wifi>, <Wifi as Source>::SourceError>,
    ) {
        match delivery {
            Ok(wifi) => self.wifi_band_use = WifiBandUse::from(wifi.as_ref()),
            Err(_) => self.wifi_band_use = WifiBandUse::ClearOfBluetooth,
        }
    }

    pub(super) fn receive_ethernet_delivery(
        &mut self,
        delivery: Result<Arc<Ethernet>, <Ethernet as Source>::SourceError>,
    ) {
        match delivery {
            Ok(ethernet) => {
                self.wired_fallback = if ethernet.connected_count() > 0 {
                    WiredFallback::Connected
                } else {
                    WiredFallback::Absent
                };
            }
            Err(_) => self.wired_fallback = WiredFallback::Absent,
        }
    }
}
