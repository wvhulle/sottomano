use sottomano_toml_config::Config;

use self::{
    reachability_group::ReachabilityGroupNode, tailnet_group::TailnetGroupNode,
    vpn_tunnels_group::VpnTunnelsGroupNode,
};
use crate::{
    group_indicators::panel_node::BoxedNode, group_menus::group_menu_state::GroupMenuState,
};
pub mod bluetooth_adapters_group;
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

use sottomano_toml_config::secrets::StoredSecret;

use self::{
    bluetooth_adapters_group::BluetoothAdaptersGroup, ethernet_ports_group::EthernetPortsGroup,
    mobile_modems_group::MobileModemsGroup, reachability_group::ReachabilityGroup,
    tailnet_group::TailnetGroup, vpn_tunnels_group::VpnTunnelsGroup,
    wifi_adapters_group::WifiAdaptersGroup,
};
use crate::panel_menus::gaming_menu::gamepad_group::GamepadGroup;

pub struct NetworkMenu {
    pub wifi_adapters_group: WifiAdaptersGroup,
    pub mobile_modems_group: MobileModemsGroup,
    pub ethernet_ports_group: EthernetPortsGroup,
    pub bluetooth_adapters_group: BluetoothAdaptersGroup,
    pub reachability_group: ReachabilityGroup,
    pub tailnet_group: TailnetGroup,
    pub vpn_tunnels_group: VpnTunnelsGroup,
}

impl NetworkMenu {
    #[must_use]
    pub fn new(tailscale_api_token: StoredSecret) -> Self {
        Self {
            wifi_adapters_group: WifiAdaptersGroup::default(),
            mobile_modems_group: MobileModemsGroup::default(),
            ethernet_ports_group: EthernetPortsGroup::default(),
            bluetooth_adapters_group: BluetoothAdaptersGroup::default(),
            reachability_group: ReachabilityGroup::default(),
            tailnet_group: match tailscale_api_token {
                StoredSecret::Present(token_path) => TailnetGroup::with_policy_file(token_path),
                StoredSecret::Absent => TailnetGroup::without_policy_file(),
            },
            vpn_tunnels_group: VpnTunnelsGroup::default(),
        }
    }
}

impl NetworkMenu {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        gamepad: &'model GamepadGroup,
    ) -> Vec<BoxedNode<'model>> {
        let fixed_groups: [BoxedNode<'model>; 3] = [
            Box::new(ReachabilityGroupNode {
                reachability: &self.reachability_group,
                config,
                node_states,
            }),
            Box::new(TailnetGroupNode {
                tailnet: &self.tailnet_group,
                config,
                node_states,
            }),
            Box::new(VpnTunnelsGroupNode {
                vpn_tunnels: &self.vpn_tunnels_group,
                config,
                node_states,
            }),
        ];
        self.wifi_adapters_group
            .group_nodes(config, node_states)
            .into_iter()
            .chain(self.mobile_modems_group.group_nodes(config, node_states))
            .chain(self.ethernet_ports_group.group_nodes(config, node_states))
            .chain(
                self.bluetooth_adapters_group
                    .group_nodes(config, node_states, gamepad),
            )
            .chain(fixed_groups)
            .collect()
    }
}
