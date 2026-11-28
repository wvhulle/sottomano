use super::IndicatorGroupInteraction;
use crate::panel_menus::{
    gaming_menu::{
        steam_downloads_group::SteamDownloadsInteraction, steam_games_group::SteamGamesInteraction,
    },
    network_menu::{
        bluetooth_adapters_group::BluetoothInteraction,
        ethernet_ports_group::EthernetPortsInteraction,
        mobile_modems_group::MobileModemsInteraction, reachability_group::ReachabilityInteraction,
        tailnet_group::TailnetInteraction, vpn_tunnels_group::VpnTunnelsInteraction,
        wifi_adapters_group::WifiAdaptersInteraction,
    },
};

impl From<ReachabilityInteraction> for IndicatorGroupInteraction {
    fn from(interaction: ReachabilityInteraction) -> Self {
        IndicatorGroupInteraction::Reachability(interaction)
    }
}

impl From<TailnetInteraction> for IndicatorGroupInteraction {
    fn from(interaction: TailnetInteraction) -> Self {
        IndicatorGroupInteraction::Tailnet(interaction)
    }
}

impl From<VpnTunnelsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: VpnTunnelsInteraction) -> Self {
        IndicatorGroupInteraction::VpnTunnels(interaction)
    }
}

impl From<WifiAdaptersInteraction> for IndicatorGroupInteraction {
    fn from(interaction: WifiAdaptersInteraction) -> Self {
        IndicatorGroupInteraction::WifiAdapters(interaction)
    }
}

impl From<SteamDownloadsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SteamDownloadsInteraction) -> Self {
        IndicatorGroupInteraction::SteamDownloads(interaction)
    }
}

impl From<SteamGamesInteraction> for IndicatorGroupInteraction {
    fn from(interaction: SteamGamesInteraction) -> Self {
        IndicatorGroupInteraction::SteamGames(interaction)
    }
}

impl From<MobileModemsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: MobileModemsInteraction) -> Self {
        IndicatorGroupInteraction::MobileModems(interaction)
    }
}

impl From<EthernetPortsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: EthernetPortsInteraction) -> Self {
        IndicatorGroupInteraction::EthernetPorts(interaction)
    }
}

impl From<BluetoothInteraction> for IndicatorGroupInteraction {
    fn from(interaction: BluetoothInteraction) -> Self {
        IndicatorGroupInteraction::BluetoothAdapters(interaction)
    }
}
