use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::node_tree::{
        CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_toml_config::Config;

use super::{
    NetworkMenu, bluetooth_adapters_group::BluetoothAdaptersMessage,
    ethernet_ports_group::EthernetPortsMessage, mobile_modems_group::MobileModemsMessage,
    reachability_group::ReachabilityMessage, tailnet_group::TailnetMessage,
    vpn_tunnels_group::VpnTunnelsMessage, wifi_adapters_group::WifiAdaptersMessage,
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
    type FromParent<'parent> = &'parent LatestSourceValue<GamepadRoster>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NetworkMenuMessage> {
        let group_place = match placement {
            DrawPlacement::MenuRow(layout) => DrawPlacement::MenuHeader(layout),
            DrawPlacement::MenuHeader(_) | DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                placement
            }
        };
        let group_views = [
            self.wifi_adapters
                .view(config, clock, placement, (), ())
                .map(NetworkMenuMessage::WifiAdapters),
            self.mobile_modems
                .view(config, clock, placement, (), ())
                .map(NetworkMenuMessage::MobileModems),
            self.ethernet_ports
                .view(config, clock, placement, (), ())
                .map(NetworkMenuMessage::EthernetPorts),
            self.bluetooth_adapters
                .view(config, clock, placement, from_parent, ())
                .map(NetworkMenuMessage::BluetoothAdapters),
            self.reachability
                .view(config, clock, group_place, (), ())
                .map(NetworkMenuMessage::Reachability),
            self.tailnet
                .view(config, clock, group_place, (), ())
                .map(NetworkMenuMessage::Tailnet),
            self.vpn_tunnels
                .view(config, clock, group_place, (), ())
                .map(NetworkMenuMessage::VpnTunnels),
        ];
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(group_views).into()
            }
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                Column::with_children(group_views).into()
            }
        }
    }

    fn update(
        &mut self,
        message: NetworkMenuMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::WifiAdapters(message) => self
                .wifi_adapters
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::WifiAdapters),
            NetworkMenuMessage::MobileModems(message) => self
                .mobile_modems
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::MobileModems),
            NetworkMenuMessage::EthernetPorts(message) => self
                .ethernet_ports
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::EthernetPorts),
            NetworkMenuMessage::BluetoothAdapters(message) => self
                .bluetooth_adapters
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::BluetoothAdapters),
            NetworkMenuMessage::Reachability(message) => self
                .reachability
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::Reachability),
            NetworkMenuMessage::Tailnet(message) => self
                .tailnet
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::Tailnet),
            NetworkMenuMessage::VpnTunnels(message) => self
                .vpn_tunnels
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::VpnTunnels),
            NetworkMenuMessage::Shared(shared) => NodeAction::Batch(vec![
                self.wifi_adapters
                    .update(
                        WifiAdaptersMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(NetworkMenuMessage::WifiAdapters),
                self.mobile_modems
                    .update(
                        MobileModemsMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(NetworkMenuMessage::MobileModems),
                self.ethernet_ports
                    .update(
                        EthernetPortsMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(NetworkMenuMessage::EthernetPorts),
                self.bluetooth_adapters
                    .update(
                        BluetoothAdaptersMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(NetworkMenuMessage::BluetoothAdapters),
                self.reachability
                    .update(
                        ReachabilityMessage::State(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(NetworkMenuMessage::Reachability),
                self.tailnet
                    .update(TailnetMessage::State(shared.clone()), config, clock, ())
                    .map(NetworkMenuMessage::Tailnet),
                self.vpn_tunnels
                    .update(VpnTunnelsMessage::State(shared), config, clock, ())
                    .map(NetworkMenuMessage::VpnTunnels),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<NetworkMenuMessage> {
        Subscription::batch([
            self.wifi_adapters
                .subscription(config, ())
                .map(NetworkMenuMessage::WifiAdapters),
            self.mobile_modems
                .subscription(config, ())
                .map(NetworkMenuMessage::MobileModems),
            self.ethernet_ports
                .subscription(config, ())
                .map(NetworkMenuMessage::EthernetPorts),
            self.bluetooth_adapters
                .subscription(config, ())
                .map(NetworkMenuMessage::BluetoothAdapters),
            self.reachability
                .subscription(config, ())
                .map(NetworkMenuMessage::Reachability),
            self.tailnet
                .subscription(config, ())
                .map(NetworkMenuMessage::Tailnet),
            self.vpn_tunnels
                .subscription(config, ())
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
        gamepad_roster: &'node LatestSourceValue<GamepadRoster>,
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
                    .cascade_groups(config, clock, layout, gamepad_roster)
                    .into_iter()
                    .map(|group| group.map(NetworkMenuMessage::BluetoothAdapters)),
            )
            .chain(iter::once(
                CascadeGroup {
                    identity: self.reachability.state.identity.clone(),
                    header: self.reachability.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        (),
                        (),
                    ),
                    rows: self.reachability.rows_view(config, clock, layout),
                }
                .map(NetworkMenuMessage::Reachability),
            ))
            .chain(iter::once(
                CascadeGroup {
                    identity: self.tailnet.state.identity.clone(),
                    header: self.tailnet.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        (),
                        (),
                    ),
                    rows: self.tailnet.rows_view(config, clock, layout),
                }
                .map(NetworkMenuMessage::Tailnet),
            ))
            .chain(iter::once(
                CascadeGroup {
                    identity: self.vpn_tunnels.state.identity.clone(),
                    header: self.vpn_tunnels.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        (),
                        (),
                    ),
                    rows: self.vpn_tunnels.rows_view(config, clock, layout),
                }
                .map(NetworkMenuMessage::VpnTunnels),
            ))
            .collect()
    }
}
