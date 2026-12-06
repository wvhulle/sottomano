use crate::group_indicators::panel_node::{ErasedGroup, ErasedNode};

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
    #[must_use]
    pub fn group_nodes<'model>(
        &'model self,
        gamepad: &'model GamepadGroup,
    ) -> Vec<ErasedNode<'model>> {
        self.wifi_adapters_group
            .group_nodes()
            .into_iter()
            .chain(self.mobile_modems_group.group_nodes())
            .chain(self.ethernet_ports_group.group_nodes())
            .chain(self.bluetooth_adapters_group.group_nodes(gamepad))
            .chain([
                ErasedGroup(&self.reachability_group).into(),
                ErasedGroup(&self.tailnet_group).into(),
                ErasedGroup(&self.vpn_tunnels_group).into(),
            ])
            .collect()
    }
}
