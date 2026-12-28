use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, MenuGroup, RestoredStates, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        IndicatorKey, hover_card_body::shown_hover_card::HoverCard,
        latest_source_value::LatestSourceValue,
    },
    menu_handles::{group_menu_topic::GroupMenuTopic, menu_group_keys::NetworkGroupKey},
};
use sottomano_system_readings::{
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::{
        bluez_bluetooth::BluetoothSource,
        ethernet_connection::EthernetSource,
        icmp_gateway_latency::{GatewayLatenciesSource, RoutedGatewaysSource},
        modem_manager_mobile::MobileModemsSource,
        wifi_connection::WifiSource,
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrorsSource,
};
use sottomano_toml_config::{Config, secrets::StoredSecret};

use self::{
    bluetooth_adapters_group::reconnect_churn_counting::ReconnectHistory,
    interface_address_sections::GatewayReadings, menu_routing::NetworkMenuMessage,
    reachability_group::ReachabilityGroup, tailnet_group::TailnetGroup,
    vpn_tunnels_group::VpnTunnelsGroup,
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

#[derive(Default)]
pub struct NetworkReadings {
    pub routed_gateways: LatestSourceValue<RoutedGatewaysSource>,
    pub gateway_latencies: LatestSourceValue<GatewayLatenciesSource>,
    pub wifi: LatestSourceValue<WifiSource>,
    pub ethernet: LatestSourceValue<EthernetSource>,
    pub mobile_modems: LatestSourceValue<MobileModemsSource>,
    pub bluetooth: LatestSourceValue<BluetoothSource>,
    pub reconnects: ReconnectHistory,
    pub kernel_errors: LatestSourceValue<DeviceKernelErrorsSource>,
}

impl NetworkReadings {
    #[must_use]
    pub fn gateways(&self) -> GatewayReadings<'_> {
        GatewayReadings {
            routed_gateways: &self.routed_gateways,
            gateway_latencies: &self.gateway_latencies,
        }
    }
}

#[derive(Clone, Copy)]
pub struct NetworkInput<'menu> {
    pub readings: &'menu NetworkReadings,
    pub connected_controllers: &'menu LatestSourceValue<ConnectedControllersSource>,
}

pub struct NetworkMenu {
    pub system_bus: BusLink<SystemBus>,
    pub readings: NetworkReadings,
    pub stored: RestoredStates,
    pub groups: BTreeMap<NetworkGroupKey, Box<dyn MenuGroup<NetworkMenu>>>,
}

impl Index<NetworkGroupKey> for NetworkMenu {
    type Output = dyn MenuGroup<NetworkMenu>;

    fn index(&self, key: NetworkGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for NetworkMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(GroupMenuTopic::Network.title())
    }
}

impl PanelNode for NetworkMenu {
    type ChildKey = NetworkGroupKey;
    type Child = dyn MenuGroup<NetworkMenu>;
    type ChildMessage = NetworkMenuMessage;
    type ChildInput<'parent> = NetworkInput<'parent>;
    type Message = NetworkMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = NetworkGroupKey> {
        self.groups.keys().cloned()
    }
}

impl NetworkMenu {
    #[must_use]
    pub fn new(tailscale_api_token: StoredSecret) -> Self {
        let tailnet = match tailscale_api_token {
            StoredSecret::Present(token_path) => TailnetGroup::with_policy_file(token_path),
            StoredSecret::Absent => TailnetGroup::without_policy_file(),
        };
        let groups: [(NetworkGroupKey, Box<dyn MenuGroup<NetworkMenu>>); 3] = [
            (
                NetworkGroupKey::Reachability,
                Box::<ReachabilityGroup>::default(),
            ),
            (NetworkGroupKey::Tailnet, Box::new(tailnet)),
            (
                NetworkGroupKey::VpnTunnels,
                Box::<VpnTunnelsGroup>::default(),
            ),
        ];
        Self {
            system_bus: BusLink::Connecting,
            readings: NetworkReadings::default(),
            stored: RestoredStates::Unrestored,
            groups: BTreeMap::from(groups),
        }
    }

    #[must_use]
    pub fn input<'menu>(
        &'menu self,
        connected_controllers: &'menu LatestSourceValue<ConnectedControllersSource>,
    ) -> NetworkInput<'menu> {
        NetworkInput {
            readings: &self.readings,
            connected_controllers,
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
        match self.group_card(key, self.input(connected_controllers), config, clock) {
            CardOffer::Card(card) => Some(card),
            CardOffer::NoCard => None,
        }
    }
}
