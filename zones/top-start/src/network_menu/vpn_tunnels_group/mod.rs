use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue, IndicatorNode,
        KeyedChildEvent, KeyedGroupMessage, ListedIndicator, NodeAction, NodeGestures,
        NodeStateMessage, group_state_changed, panel_node::PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::vpn_tunnel_indicators::VpnTunnelIndicatorKey,
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_vpn_connections::{NetworkManagerVpns, NetworkManagerVpnsSource},
        wireguard_tunnels::{
            Tunnel, TunnelAddress, TunnelAddressSource, Wireguard, WireguardSource,
        },
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{vpn_connection::VpnConnectionRow, wireguard_tunnel::WireguardTunnel};
use crate::network_menu::{NetworkInput, NetworkMenu, menu_routing::NetworkMenuMessage};

mod tunnel_cards;
mod vpn_connection;
mod wireguard_tunnel;

pub struct VpnTunnelsGroup {
    pub wireguard: LatestSourceValue<WireguardSource>,
    pub network_manager_vpns: LatestSourceValue<NetworkManagerVpnsSource>,
    pub indicators: BTreeMap<VpnTunnelIndicatorKey, Box<dyn IndicatorNode<VpnTunnelsGroup>>>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Clone, Copy)]
pub struct VpnTunnelsInput<'parent> {
    pub wireguard: &'parent LatestSourceValue<WireguardSource>,
    pub network_manager_vpns: &'parent LatestSourceValue<NetworkManagerVpnsSource>,
    pub system_bus: &'parent BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum VpnIndicatorMessage {
    SwitchPressed { position: SwitchPosition },
    Address(Result<TunnelAddress, <TunnelAddressSource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum VpnTunnelsMessage {
    Wireguard(Result<Wireguard, <WireguardSource as Source>::SourceError>),
    NetworkManagerVpns(
        Result<NetworkManagerVpns, <NetworkManagerVpnsSource as Source>::SourceError>,
    ),
    Indicator(KeyedChildEvent<VpnTunnelIndicatorKey, VpnIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<VpnTunnelIndicatorKey, VpnIndicatorMessage>> for VpnTunnelsMessage {
    fn from(event: KeyedChildEvent<VpnTunnelIndicatorKey, VpnIndicatorMessage>) -> Self {
        VpnTunnelsMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for VpnTunnelsMessage {
    fn from(message: NodeStateMessage) -> Self {
        VpnTunnelsMessage::State(message)
    }
}

impl Index<VpnTunnelIndicatorKey> for VpnTunnelsGroup {
    type Output = dyn IndicatorNode<VpnTunnelsGroup>;

    fn index(&self, key: VpnTunnelIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for VpnTunnelsGroup {
    type ChildKey = VpnTunnelIndicatorKey;
    type Child = dyn IndicatorNode<VpnTunnelsGroup>;
    type ChildMessage = VpnIndicatorMessage;
    type ChildInput<'parent> = VpnTunnelsInput<'parent>;
    type Message = VpnTunnelsMessage;

    fn child_keys(&self) -> impl Iterator<Item = VpnTunnelIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for VpnTunnelsGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::VpnTunnels.title())
    }
}

impl Default for VpnTunnelsGroup {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            wireguard: LatestSourceValue::default(),
            network_manager_vpns: LatestSourceValue::default(),
            indicators: BTreeMap::new(),
            state: GroupState::default(),
        }
    }
}

impl VpnTunnelsGroup {
    fn reconcile_tunnels(
        &mut self,
        group_key: &NetworkGroupKey,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VpnTunnelsMessage> {
        let tunnels = self
            .wireguard
            .get()
            .map_or(&[][..], |wireguard| wireguard.tunnels.as_slice());
        self.indicators.retain(|key, _entry| match key {
            VpnTunnelIndicatorKey::WireguardTunnel { name } => {
                tunnels.iter().any(|tunnel| tunnel.name == *name)
            }
            VpnTunnelIndicatorKey::VpnConnection { .. } => true,
        });
        let keyed_tunnel = |tunnel: &Tunnel| VpnTunnelIndicatorKey::WireguardTunnel {
            name: tunnel.name.clone(),
        };
        tunnels.iter().for_each(|tunnel| {
            let key = keyed_tunnel(tunnel);
            if !self.indicators.contains_key(&key) {
                Self::renew_indicator(
                    &mut self.indicators,
                    (key, Box::new(WireguardTunnel::from(tunnel.clone()))),
                    group_key,
                    &self.state,
                );
            }
        });
        let input = VpnTunnelsInput {
            wireguard: &self.wireguard,
            network_manager_vpns: &self.network_manager_vpns,
            system_bus: &self.system_bus,
        };
        Self::readings_changed(
            &mut self.indicators,
            |_key| true,
            input,
            group_key,
            config,
            clock,
        )
    }

    fn reconcile_connections(&mut self, group_key: &NetworkGroupKey) {
        let connections = self
            .network_manager_vpns
            .get()
            .map_or(&[][..], |vpns| vpns.connections.as_slice());
        self.indicators.retain(|key, _entry| match key {
            VpnTunnelIndicatorKey::VpnConnection { name } => connections
                .iter()
                .any(|connection| connection.name == *name),
            VpnTunnelIndicatorKey::WireguardTunnel { .. } => true,
        });
        connections.iter().for_each(|connection| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    VpnTunnelIndicatorKey::VpnConnection {
                        name: connection.name.clone(),
                    },
                    Box::new(VpnConnectionRow::from(connection.clone())),
                ),
                group_key,
                &self.state,
            );
        });
    }
}

impl GroupNode for VpnTunnelsGroup {
    type Parent = NetworkMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                Phosphor::Path(Weight::Regular).into(),
                "Each WireGuard tunnel",
                WireguardTunnel::listed_sections(),
            )
            .pressed(&WireguardTunnel::listed_presses()),
            ListedIndicator::discovered(
                VpnConnectionRow::discovered_glyph(),
                "Each VPN connection",
                VpnConnectionRow::listed_sections(),
            )
            .pressed(&VpnConnectionRow::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: NetworkInput<'node>) -> VpnTunnelsInput<'node> {
        VpnTunnelsInput {
            wireguard: &self.wireguard,
            network_manager_vpns: &self.network_manager_vpns,
            system_bus: &self.system_bus,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ShieldCheck(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let _input = self.child_input(input);
        let icon = self
            .node_glyph()
            .view(config.theme.font.icon_size_px, text_color);
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &NetworkGroupKey,
        message: VpnTunnelsMessage,
        _input: NetworkInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VpnTunnelsMessage> {
        match message {
            VpnTunnelsMessage::Wireguard(delivery) => {
                self.wireguard.receive(delivery, clock);
                self.reconcile_tunnels(group_key, config, clock)
            }
            VpnTunnelsMessage::NetworkManagerVpns(delivery) => {
                self.network_manager_vpns.receive(delivery, clock);
                self.reconcile_connections(group_key);
                NodeAction::None
            }
            VpnTunnelsMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = VpnTunnelsInput {
                    wireguard: &self.wireguard,
                    network_manager_vpns: &self.network_manager_vpns,
                    system_bus: &self.system_bus,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            VpnTunnelsMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        input: NetworkInput<'_>,
        config: &Config,
    ) -> Subscription<VpnTunnelsMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(|system_bus| source_subscription(WireguardSource { system_bus }))
                .map(VpnTunnelsMessage::Wireguard),
            self.system_bus
                .subscription(|system_bus| {
                    source_subscription(NetworkManagerVpnsSource { system_bus })
                })
                .map(VpnTunnelsMessage::NetworkManagerVpns),
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<NetworkGroupKey, VpnTunnelsMessage>> for NetworkMenuMessage {
    fn from(keyed: KeyedGroupMessage<NetworkGroupKey, VpnTunnelsMessage>) -> Self {
        NetworkMenuMessage::VpnTunnels(keyed.message)
    }
}

impl TryFrom<NetworkMenuMessage> for VpnTunnelsMessage {
    type Error = NetworkMenuMessage;

    fn try_from(message: NetworkMenuMessage) -> Result<Self, NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::VpnTunnels(message) => Ok(message),
            other => Err(other),
        }
    }
}
