use gamepad_steer_proxy::radio_band_sharing::WifiBand;
use sottomano_system_readings::network_connectivity::{
    network_manager_proxies::NetworkName,
    wifi_connection::{AccessPointAssociation, Wifi},
};
use uom::si::f64::Frequency;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WifiBandUse<'wifi> {
    ClearOfBluetooth,
    SharingBluetoothBand {
        network_name: &'wifi str,
        frequency: Frequency,
    },
}

impl<'wifi> From<&'wifi Wifi> for WifiBandUse<'wifi> {
    fn from(wifi: &'wifi Wifi) -> Self {
        wifi.adapters
            .iter()
            .filter_map(|adapter| match &adapter.link {
                AccessPointAssociation::Associated(link) => Some(link),
                AccessPointAssociation::Unassociated => None,
            })
            .fold(WifiBandUse::ClearOfBluetooth, |band_use, link| {
                match (band_use, WifiBand::from(link.frequency)) {
                    (WifiBandUse::ClearOfBluetooth, WifiBand::SharedWithBluetooth) => {
                        WifiBandUse::SharingBluetoothBand {
                            network_name: match &link.ssid {
                                NetworkName::Broadcast(ssid) => ssid.as_str(),
                                NetworkName::Hidden => "hidden network",
                            },
                            frequency: link.frequency,
                        }
                    }
                    (band_use, _) => band_use,
                }
            })
    }
}
