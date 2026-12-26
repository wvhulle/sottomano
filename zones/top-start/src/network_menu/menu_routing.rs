use std::iter;

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
    menu_handles::node_key::NodeKey,
};
use sottomano_system_readings::{
    Source,
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::icmp_gateway_latency::{
        GatewayLatencies, GatewayLatenciesSource, RoutedGateways, RoutedGatewaysSource,
    },
};
use sottomano_toml_config::Config;

use super::{
    NetworkMenu,
    bluetooth_adapters_group::BluetoothAdaptersMessage,
    ethernet_ports_group::{EthernetPortsMessage, ethernet_port::EthernetPortGroup},
    interface_address_sections::GatewayReadings,
    mobile_modems_group::MobileModemsMessage,
    reachability_group::ReachabilityMessage,
    tailnet_group::TailnetMessage,
    vpn_tunnels_group::VpnTunnelsMessage,
    wifi_adapters_group::{WifiAdaptersMessage, wifi_adapter::WifiAdapterGroup},
};

#[derive(Debug, Clone)]
pub enum NetworkMenuMessage {
    RoutedGateways(Result<RoutedGateways, <RoutedGatewaysSource as Source>::SourceError>),
    GatewayLatencies(Result<GatewayLatencies, <GatewayLatenciesSource as Source>::SourceError>),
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
    type FromParent<'parent> = &'parent LatestSourceValue<ConnectedControllersSource>;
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
            DrawPlacement::IndicatorRow(layout) => DrawPlacement::GroupRow(layout),
            DrawPlacement::GroupRow(_) | DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                placement
            }
        };
        let group_views = [
            self.wifi_adapters
                .view(config, clock, placement, (), self.gateway_readings())
                .map(NetworkMenuMessage::WifiAdapters),
            self.mobile_modems
                .view(config, clock, placement, (), ())
                .map(NetworkMenuMessage::MobileModems),
            self.ethernet_ports
                .view(config, clock, placement, (), self.gateway_readings())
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
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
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
                .update(
                    message,
                    config,
                    clock,
                    GatewayReadings {
                        routed_gateways: &self.routed_gateways,
                        gateway_latencies: &self.gateway_latencies,
                    },
                )
                .map(NetworkMenuMessage::WifiAdapters),
            NetworkMenuMessage::MobileModems(message) => self
                .mobile_modems
                .update(message, config, clock, ())
                .map(NetworkMenuMessage::MobileModems),
            NetworkMenuMessage::EthernetPorts(message) => self
                .ethernet_ports
                .update(
                    message,
                    config,
                    clock,
                    GatewayReadings {
                        routed_gateways: &self.routed_gateways,
                        gateway_latencies: &self.gateway_latencies,
                    },
                )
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
            NetworkMenuMessage::RoutedGateways(delivery) => {
                self.routed_gateways.receive(delivery, clock);
                match self.routed_gateways.get() {
                    Some(_) => self.gateway_latencies.inputs_found(),
                    None => self.gateway_latencies.inputs_missing(),
                }
                NodeAction::None
            }
            NetworkMenuMessage::GatewayLatencies(delivery) => {
                self.gateway_latencies.receive(delivery, clock);
                NodeAction::None
            }
            NetworkMenuMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);
                NodeAction::Batch(vec![
                    self.wifi_adapters
                        .update(
                            WifiAdaptersMessage::Shared(shared.clone()),
                            config,
                            clock,
                            GatewayReadings {
                                routed_gateways: &self.routed_gateways,
                                gateway_latencies: &self.gateway_latencies,
                            },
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
                            GatewayReadings {
                                routed_gateways: &self.routed_gateways,
                                gateway_latencies: &self.gateway_latencies,
                            },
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
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<NetworkMenuMessage> {
        let adapter_card_open = self
            .wifi_adapters
            .adapters
            .values()
            .flat_map(WifiAdapterGroup::row_livenesses)
            .chain(
                self.ethernet_ports
                    .ports
                    .values()
                    .flat_map(EthernetPortGroup::row_livenesses),
            )
            .any(|liveness| liveness == Liveness::Open);
        let gateways = if adapter_card_open {
            Subscription::batch([
                self.system_bus
                    .subscription(|system_bus| {
                        source_subscription(RoutedGatewaysSource { system_bus })
                    })
                    .map(NetworkMenuMessage::RoutedGateways),
                self.routed_gateways
                    .get()
                    .map_or_else(Subscription::none, |routed_gateways| {
                        source_subscription(GatewayLatenciesSource {
                            routed: routed_gateways.clone(),
                        })
                    })
                    .map(NetworkMenuMessage::GatewayLatencies),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            gateways,
            self.wifi_adapters
                .subscription(config, self.gateway_readings())
                .map(NetworkMenuMessage::WifiAdapters),
            self.mobile_modems
                .subscription(config, ())
                .map(NetworkMenuMessage::MobileModems),
            self.ethernet_ports
                .subscription(config, self.gateway_readings())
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
        connected_controllers: &'node LatestSourceValue<ConnectedControllersSource>,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, NetworkMenuMessage>> {
        self.wifi_adapters
            .cascade_groups(
                self.gateway_readings(),
                config,
                clock,
                layout,
                open_submenus,
            )
            .into_iter()
            .map(|group| group.map(NetworkMenuMessage::WifiAdapters))
            .chain(
                self.mobile_modems
                    .cascade_groups(config, clock, layout, open_submenus)
                    .into_iter()
                    .map(|group| group.map(NetworkMenuMessage::MobileModems)),
            )
            .chain(
                self.ethernet_ports
                    .cascade_groups(
                        self.gateway_readings(),
                        config,
                        clock,
                        layout,
                        open_submenus,
                    )
                    .into_iter()
                    .map(|group| group.map(NetworkMenuMessage::EthernetPorts)),
            )
            .chain(
                self.bluetooth_adapters
                    .cascade_groups(config, clock, layout, connected_controllers, open_submenus)
                    .into_iter()
                    .map(|group| group.map(NetworkMenuMessage::BluetoothAdapters)),
            )
            .chain(iter::once(
                CascadeGroup::with_rows_when_open(
                    self.reachability.state.key.clone(),
                    self.reachability
                        .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                    open_submenus,
                    || self.reachability.rows_view(config, clock, layout),
                )
                .map(NetworkMenuMessage::Reachability),
            ))
            .chain(iter::once(
                CascadeGroup::with_rows_when_open(
                    self.tailnet.state.key.clone(),
                    self.tailnet
                        .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                    open_submenus,
                    || self.tailnet.rows_view(config, clock, layout),
                )
                .map(NetworkMenuMessage::Tailnet),
            ))
            .chain(iter::once(
                CascadeGroup::with_rows_when_open(
                    self.vpn_tunnels.state.key.clone(),
                    self.vpn_tunnels
                        .view(config, clock, DrawPlacement::GroupRow(layout), (), ()),
                    open_submenus,
                    || self.vpn_tunnels.rows_view(config, clock, layout),
                )
                .map(NetworkMenuMessage::VpnTunnels),
            ))
            .collect()
    }
}
