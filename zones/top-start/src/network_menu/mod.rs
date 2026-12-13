use sottomano_panel_nodes::gamepad_roster::GamepadRoster;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    bluetooth_adapters_group::BluetoothAdapters, ethernet_ports_group::EthernetPorts,
    mobile_modems_group::MobileModems, reachability_group::ReachabilityGroup,
    tailnet_group::TailnetGroup, vpn_tunnels_group::VpnTunnelsGroup,
    wifi_adapters_group::WifiAdapters,
};

pub mod bluetooth_adapters_group;
mod discovery_freshness;
mod echo_probe_window_rows;
pub mod ethernet_ports_group;
mod interface_address_sections;
mod interface_group_titles;
pub mod menu_routing;
pub mod mobile_modems_group;
pub mod reachability_group;
pub mod tailnet_group;
pub mod vpn_tunnels_group;
pub mod wifi_adapters_group;

pub struct NetworkMenu {
    pub wifi_adapters: WifiAdapters,
    pub mobile_modems: MobileModems,
    pub ethernet_ports: EthernetPorts,
    pub bluetooth_adapters: BluetoothAdapters,
    pub reachability: ReachabilityGroup,
    pub tailnet: TailnetGroup,
    pub vpn_tunnels: VpnTunnelsGroup,
}

impl NetworkMenu {
    #[must_use]
    pub fn new(tailscale_api_token: StoredSecret) -> Self {
        Self {
            wifi_adapters: WifiAdapters::default(),
            mobile_modems: MobileModems::default(),
            ethernet_ports: EthernetPorts::default(),
            bluetooth_adapters: BluetoothAdapters::default(),
            reachability: ReachabilityGroup::default(),
            tailnet: match tailscale_api_token {
                StoredSecret::Present(token_path) => TailnetGroup::with_policy_file(token_path),
                StoredSecret::Absent => TailnetGroup::without_policy_file(),
            },
            vpn_tunnels: VpnTunnelsGroup::default(),
        }
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        gamepad_roster: &LatestSourceValue<GamepadRoster>,
    ) -> Option<HoverCard> {
        let identity = &key.group;
        let row = NodeName::Named(key.name.clone());
        match identity.family {
            IndicatorGroupFamily::WifiAdapters => {
                self.wifi_adapters.card(config, identity, &row, clock)
            }
            IndicatorGroupFamily::MobileModems => {
                self.mobile_modems.card(config, identity, &row, clock)
            }
            IndicatorGroupFamily::EthernetPorts => {
                self.ethernet_ports.card(config, identity, &row, clock)
            }
            IndicatorGroupFamily::BluetoothAdapters => {
                self.bluetooth_adapters
                    .card(config, clock, identity, &row, gamepad_roster)
            }
            IndicatorGroupFamily::Reachability => self.reachability.card(config, clock, &row),
            IndicatorGroupFamily::Tailnet => self.tailnet.card(config, clock, &row),
            IndicatorGroupFamily::VpnTunnels => self.vpn_tunnels.card(config, clock, &row),
            _ => None,
        }
    }
}
