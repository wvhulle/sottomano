use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, CardOffer};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_readings::{
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::icmp_gateway_latency::{GatewayLatenciesSource, RoutedGatewaysSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    bluetooth_adapters_group::BluetoothAdapters, ethernet_ports_group::EthernetPorts,
    interface_address_sections::GatewayReadings, mobile_modems_group::MobileModems,
    reachability_group::ReachabilityGroup, tailnet_group::TailnetGroup,
    vpn_tunnels_group::VpnTunnelsGroup, wifi_adapters_group::WifiAdapters,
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
    pub system_bus: BusLink<SystemBus>,
    pub routed_gateways: LatestSourceValue<RoutedGatewaysSource>,
    pub gateway_latencies: LatestSourceValue<GatewayLatenciesSource>,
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
            system_bus: BusLink::Connecting,
            routed_gateways: LatestSourceValue::default(),
            gateway_latencies: LatestSourceValue::default(),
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

    fn gateway_readings(&self) -> GatewayReadings<'_> {
        GatewayReadings {
            routed_gateways: &self.routed_gateways,
            gateway_latencies: &self.gateway_latencies,
        }
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
    ) -> Option<HoverCard> {
        let group_key = &key.group;
        let row = NodeName::Named(key.name.clone());
        let offer = match group_key.family {
            IndicatorGroupFamily::WifiAdapters => {
                self.wifi_adapters
                    .card(self.gateway_readings(), group_key, &row, config, clock)
            }
            IndicatorGroupFamily::MobileModems => {
                self.mobile_modems.card(group_key, &row, config, clock)
            }
            IndicatorGroupFamily::EthernetPorts => {
                self.ethernet_ports
                    .card(self.gateway_readings(), group_key, &row, config, clock)
            }
            IndicatorGroupFamily::BluetoothAdapters => {
                self.bluetooth_adapters
                    .card(connected_controllers, group_key, &row, config, clock)
            }
            IndicatorGroupFamily::Reachability => self.reachability.card(&row, config, clock),
            IndicatorGroupFamily::Tailnet => self.tailnet.card(&row, config, clock),
            IndicatorGroupFamily::VpnTunnels => self.vpn_tunnels.card(&row, config, clock),
            _ => CardOffer::NoCard,
        };
        match offer {
            CardOffer::Card(card) => Some(card),
            CardOffer::NoCard => None,
        }
    }
}
