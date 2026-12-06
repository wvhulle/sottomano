use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{
    NetworkMenu, NetworkMenuInput,
    bluetooth_adapters_group::{BluetoothAdaptersInput, BluetoothAdaptersMessage},
    ethernet_ports_group::EthernetPortsMessage,
    mobile_modems_group::MobileModemsMessage,
    reachability_group::ReachabilityMessage,
    tailnet_group::TailnetMessage,
    vpn_tunnels_group::VpnTunnelsMessage,
    wifi_adapters_group::WifiAdaptersMessage,
};
use crate::{
    group_indicators::node_tree::{
        CascadeGroup, NodeAction, NodePlace, NodeStateMessage, PanelNode,
    },
    top_end_zone::gaming_menu::gamepad_group::GamepadGroup,
};

#[derive(Debug, Clone)]
pub enum NetworkMenuMessage {
    WifiAdapters(WifiAdaptersMessage),
    MobileModems(MobileModemsMessage),
    EthernetPorts(EthernetPortsMessage),
    BluetoothAdapters(BluetoothAdaptersMessage),
    Reachability(ReachabilityMessage),
    Tailnet(TailnetMessage),
    VpnTunnels(VpnTunnelsMessage),
    Shared(NodeStateMessage),
}

impl PanelNode for NetworkMenu {
    type Message = NetworkMenuMessage;
    type Input<'input> = NetworkMenuInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: NetworkMenuInput<'node>,
    ) -> Element<'node, NetworkMenuMessage> {
        let group_place = match input.place {
            NodePlace::MenuRow(layout) => NodePlace::MenuHeader(layout),
            NodePlace::MenuHeader(_) | NodePlace::PanelItem | NodePlace::Handle(_) => input.place,
        };
        let group_views = [
            self.wifi_adapters
                .view(config, clock, input.place)
                .map(NetworkMenuMessage::WifiAdapters),
            self.mobile_modems
                .view(config, clock, input.place)
                .map(NetworkMenuMessage::MobileModems),
            self.ethernet_ports
                .view(config, clock, input.place)
                .map(NetworkMenuMessage::EthernetPorts),
            self.bluetooth_adapters
                .view(
                    config,
                    clock,
                    BluetoothAdaptersInput {
                        gamepad: input.gamepad,
                        place: input.place,
                    },
                )
                .map(NetworkMenuMessage::BluetoothAdapters),
            self.reachability
                .view(config, clock, group_place)
                .map(NetworkMenuMessage::Reachability),
            self.tailnet
                .view(config, clock, group_place)
                .map(NetworkMenuMessage::Tailnet),
            self.vpn_tunnels
                .view(config, clock, group_place)
                .map(NetworkMenuMessage::VpnTunnels),
        ];
        match input.place {
            NodePlace::PanelItem | NodePlace::Handle(_) => Row::with_children(group_views).into(),
            NodePlace::MenuRow(_) | NodePlace::MenuHeader(_) => {
                Column::with_children(group_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: NetworkMenuMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::WifiAdapters(message) => self
                .wifi_adapters
                .update(message, config, clock)
                .map(NetworkMenuMessage::WifiAdapters),
            NetworkMenuMessage::MobileModems(message) => self
                .mobile_modems
                .update(message, config, clock)
                .map(NetworkMenuMessage::MobileModems),
            NetworkMenuMessage::EthernetPorts(message) => self
                .ethernet_ports
                .update(message, config, clock)
                .map(NetworkMenuMessage::EthernetPorts),
            NetworkMenuMessage::BluetoothAdapters(message) => self
                .bluetooth_adapters
                .update(message, config, clock)
                .map(NetworkMenuMessage::BluetoothAdapters),
            NetworkMenuMessage::Reachability(message) => self
                .reachability
                .update(message, config, clock)
                .map(NetworkMenuMessage::Reachability),
            NetworkMenuMessage::Tailnet(message) => self
                .tailnet
                .update(message, config, clock)
                .map(NetworkMenuMessage::Tailnet),
            NetworkMenuMessage::VpnTunnels(message) => self
                .vpn_tunnels
                .update(message, config, clock)
                .map(NetworkMenuMessage::VpnTunnels),
            NetworkMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.wifi_adapters
                    .update(WifiAdaptersMessage::Shared(shared.clone()), config, clock)
                    .map(NetworkMenuMessage::WifiAdapters),
                self.mobile_modems
                    .update(MobileModemsMessage::Shared(shared.clone()), config, clock)
                    .map(NetworkMenuMessage::MobileModems),
                self.ethernet_ports
                    .update(EthernetPortsMessage::Shared(shared.clone()), config, clock)
                    .map(NetworkMenuMessage::EthernetPorts),
                self.bluetooth_adapters
                    .update(
                        BluetoothAdaptersMessage::Shared(shared.clone()),
                        config,
                        clock,
                    )
                    .map(NetworkMenuMessage::BluetoothAdapters),
                self.reachability
                    .update(ReachabilityMessage::State(shared.clone()), config, clock)
                    .map(NetworkMenuMessage::Reachability),
                self.tailnet
                    .update(TailnetMessage::State(shared.clone()), config, clock)
                    .map(NetworkMenuMessage::Tailnet),
                self.vpn_tunnels
                    .update(VpnTunnelsMessage::State(shared), config, clock)
                    .map(NetworkMenuMessage::VpnTunnels),
            ]),
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<NetworkMenuMessage> {
        Subscription::batch([
            self.wifi_adapters
                .subscription(config)
                .map(NetworkMenuMessage::WifiAdapters),
            self.mobile_modems
                .subscription(config)
                .map(NetworkMenuMessage::MobileModems),
            self.ethernet_ports
                .subscription(config)
                .map(NetworkMenuMessage::EthernetPorts),
            self.bluetooth_adapters
                .subscription(config)
                .map(NetworkMenuMessage::BluetoothAdapters),
            self.reachability
                .subscription(config)
                .map(NetworkMenuMessage::Reachability),
            self.tailnet
                .subscription(config)
                .map(NetworkMenuMessage::Tailnet),
            self.vpn_tunnels
                .subscription(config)
                .map(NetworkMenuMessage::VpnTunnels),
        ])
    }
}

impl NetworkMenu {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        gamepad: &'node GamepadGroup,
    ) -> Vec<CascadeGroup<'node, NetworkMenuMessage>> {
        self.wifi_adapters
            .cascade_groups(config, clock, layout)
            .into_iter()
            .map(|group| group.map(NetworkMenuMessage::WifiAdapters))
            .chain(
                self.mobile_modems
                    .cascade_groups(config, clock, layout)
                    .into_iter()
                    .map(|group| group.map(NetworkMenuMessage::MobileModems)),
            )
            .chain(
                self.ethernet_ports
                    .cascade_groups(config, clock, layout)
                    .into_iter()
                    .map(|group| group.map(NetworkMenuMessage::EthernetPorts)),
            )
            .chain(
                self.bluetooth_adapters
                    .cascade_groups(config, clock, layout, gamepad)
                    .into_iter()
                    .map(|group| group.map(NetworkMenuMessage::BluetoothAdapters)),
            )
            .chain(std::iter::once(
                CascadeGroup {
                    identity: self.reachability.state.identity.clone(),
                    header: self
                        .reachability
                        .view(config, clock, NodePlace::MenuHeader(layout)),
                    rows: self.reachability.rows_view(config, clock, layout),
                }
                .map(NetworkMenuMessage::Reachability),
            ))
            .chain(std::iter::once(
                CascadeGroup {
                    identity: self.tailnet.state.identity.clone(),
                    header: self
                        .tailnet
                        .view(config, clock, NodePlace::MenuHeader(layout)),
                    rows: self.tailnet.rows_view(config, clock, layout),
                }
                .map(NetworkMenuMessage::Tailnet),
            ))
            .chain(std::iter::once(
                CascadeGroup {
                    identity: self.vpn_tunnels.state.identity.clone(),
                    header: self
                        .vpn_tunnels
                        .view(config, clock, NodePlace::MenuHeader(layout)),
                    rows: self.vpn_tunnels.rows_view(config, clock, layout),
                }
                .map(NetworkMenuMessage::VpnTunnels),
            ))
            .collect()
    }
}
