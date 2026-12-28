use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
        panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::vpn_tunnel_indicators::VpnTunnelIndicatorKey,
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

mod tunnel_cards;
mod vpn_connection;
mod wireguard_tunnel;

pub struct VpnTunnelsGroup {
    pub wireguard: LatestSourceValue<WireguardSource>,
    pub network_manager_vpns: LatestSourceValue<NetworkManagerVpnsSource>,
    pub indicators: ChildNodes<VpnTunnelsGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for VpnTunnelsGroup {
    type ChildKey = VpnTunnelIndicatorKey;
    type Child = dyn IndicatorNode<VpnTunnelsGroup>;
    type ChildMessage = VpnIndicatorMessage;
    type ChildInput<'parent> = VpnTunnelsInput<'parent>;
    type Message = VpnTunnelsMessage;

    fn child_keys(&self) -> impl Iterator<Item = VpnTunnelIndicatorKey> {
        self.indicators.entries.keys().cloned()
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
            indicators: ChildNodes::default(),
            state: GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::VpnTunnels)),
        }
    }
}

impl VpnTunnelsGroup {
    fn input(&self) -> VpnTunnelsInput<'_> {
        VpnTunnelsInput {
            wireguard: &self.wireguard,
            network_manager_vpns: &self.network_manager_vpns,
            system_bus: &self.system_bus,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, VpnTunnelsMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, VpnTunnelsMessage> {
        let input = self.input();
        let icon = IconGlyph::from(Phosphor::ShieldCheck(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: HeadlineValue::Absent,
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, self.input(), config, clock)
    }

    fn reconcile_tunnels(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VpnTunnelsMessage> {
        let tunnels = self
            .wireguard
            .get()
            .map_or(&[][..], |wireguard| wireguard.tunnels.as_slice());
        self.indicators.entries.retain(|key, _entry| match key {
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
            if !self.indicators.entries.contains_key(&key) {
                self.indicators.renew_quiet(
                    &self.state,
                    key,
                    WireguardTunnel::from(tunnel.clone()),
                );
            }
        });
        let input = VpnTunnelsInput {
            wireguard: &self.wireguard,
            network_manager_vpns: &self.network_manager_vpns,
            system_bus: &self.system_bus,
        };
        self.indicators
            .all_readings_changed(input, &self.state, config, clock)
    }

    fn reconcile_connections(&mut self) {
        let connections = self
            .network_manager_vpns
            .get()
            .map_or(&[][..], |vpns| vpns.connections.as_slice());
        self.indicators.entries.retain(|key, _entry| match key {
            VpnTunnelIndicatorKey::VpnConnection { name } => connections
                .iter()
                .any(|connection| connection.name == *name),
            VpnTunnelIndicatorKey::WireguardTunnel { .. } => true,
        });
        connections.iter().for_each(|connection| {
            self.indicators.renew_quiet(
                &self.state,
                VpnTunnelIndicatorKey::VpnConnection {
                    name: connection.name.clone(),
                },
                VpnConnectionRow::from(connection.clone()),
            );
        });
    }

    pub fn update(
        &mut self,
        message: VpnTunnelsMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VpnTunnelsMessage> {
        match message {
            VpnTunnelsMessage::Wireguard(delivery) => {
                self.wireguard.receive(delivery, clock);
                self.reconcile_tunnels(config, clock)
            }
            VpnTunnelsMessage::NetworkManagerVpns(delivery) => {
                self.network_manager_vpns.receive(delivery, clock);
                self.reconcile_connections();
                NodeAction::None
            }
            VpnTunnelsMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = VpnTunnelsInput {
                    wireguard: &self.wireguard,
                    network_manager_vpns: &self.network_manager_vpns,
                    system_bus: &self.system_bus,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            VpnTunnelsMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<VpnTunnelsMessage> {
        Subscription::batch([
            self.system_bus
                .subscription(|system_bus| source_subscription(WireguardSource { system_bus }))
                .map(VpnTunnelsMessage::Wireguard),
            self.system_bus
                .subscription(|system_bus| {
                    source_subscription(NetworkManagerVpnsSource { system_bus })
                })
                .map(VpnTunnelsMessage::NetworkManagerVpns),
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
