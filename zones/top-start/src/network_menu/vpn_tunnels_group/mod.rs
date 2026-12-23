use std::{collections::BTreeMap, mem::take, sync::Arc};

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
    PanelItem, PanelNode, PinState, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{push_polled_subscription, pushed_subscription},
        clock::Clock,
    },
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_vpn_connections::{NetworkManagerVpns, NetworkManagerVpnsSource},
        wireguard_tunnels::{Tunnel, TunnelAddress, Wireguard, WireguardSource},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    vpn_connection::{VpnConnectionMessage, VpnConnectionRow},
    wireguard_tunnel::{WireguardTunnel, WireguardTunnelMessage},
};

mod tunnel_cards;
pub mod vpn_connection;
pub mod wireguard_tunnel;

pub struct VpnTunnelsGroup {
    pub wireguard: LatestSourceValue<WireguardSource>,
    pub network_manager_vpns: LatestSourceValue<NetworkManagerVpnsSource>,
    pub tunnels: BTreeMap<String, WireguardTunnel>,
    pub connections: BTreeMap<String, VpnConnectionRow>,
    pub restored: RestoredStates,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum VpnTunnelsMessage {
    Wireguard(Result<Arc<Wireguard>, <WireguardSource as Source>::SourceError>),
    NetworkManagerVpns(
        Result<Arc<NetworkManagerVpns>, <NetworkManagerVpnsSource as Source>::SourceError>,
    ),
    Tunnel(String, WireguardTunnelMessage),
    Connection(String, VpnConnectionMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for VpnTunnelsMessage {
    fn from(message: NodeStateMessage) -> Self {
        VpnTunnelsMessage::State(message)
    }
}

fn tunnel_action(
    tunnel_name: &str,
    action: NodeAction<WireguardTunnelMessage>,
) -> NodeAction<VpnTunnelsMessage> {
    let tunnel_name = tunnel_name.to_owned();
    action.map(move |message| VpnTunnelsMessage::Tunnel(tunnel_name.clone(), message))
}

fn connection_action(
    connection_name: &str,
    action: NodeAction<VpnConnectionMessage>,
) -> NodeAction<VpnTunnelsMessage> {
    let connection_name = connection_name.to_owned();
    action.map(move |message| VpnTunnelsMessage::Connection(connection_name.clone(), message))
}

impl Default for VpnTunnelsGroup {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            wireguard: LatestSourceValue::default(),
            network_manager_vpns: LatestSourceValue::default(),
            tunnels: BTreeMap::new(),
            connections: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
            state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::VpnTunnels,
            )),
        }
    }
}

impl VpnTunnelsGroup {
    fn new_row_state(&self, name: &NodeName) -> IndicatorState {
        let mut state = IndicatorState::from(self.state.row_key(name));
        self.restored.prepare(&mut state);
        state
    }

    fn reconcile_tunnels(&mut self) {
        let tunnels = self
            .wireguard
            .get()
            .map(|wireguard| wireguard.tunnels.clone())
            .unwrap_or_default();
        let mut previous = take(&mut self.tunnels);
        self.tunnels = tunnels
            .into_iter()
            .map(|tunnel| {
                let row = match previous.remove(&tunnel.name) {
                    Some(mut kept) => {
                        kept.tunnel = tunnel.clone();
                        kept
                    }
                    None => WireguardTunnel {
                        system_bus: self.system_bus.clone(),
                        state: self.new_row_state(&WireguardTunnel::row_name(&tunnel)),
                        tunnel_address: LatestSourceValue::default(),
                        tunnel: tunnel.clone(),
                    },
                };
                (tunnel.name, row)
            })
            .collect();
    }

    fn reconcile_connections(&mut self) {
        let connections = self
            .network_manager_vpns
            .get()
            .map(|vpns| vpns.connections.clone())
            .unwrap_or_default();
        let mut previous = take(&mut self.connections);
        self.connections = connections
            .into_iter()
            .map(|connection| {
                let row = match previous.remove(&connection.name) {
                    Some(mut kept) => {
                        kept.connection = connection.clone();
                        kept
                    }
                    None => VpnConnectionRow {
                        system_bus: self.system_bus.clone(),
                        state: self.new_row_state(&VpnConnectionRow::row_name(&connection)),
                        connection: connection.clone(),
                    },
                };
                (connection.name, row)
            })
            .collect();
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, VpnTunnelsMessage>) -> Placed,
    ) -> Vec<Placed> {
        self.tunnels
            .iter()
            .filter(|(_, tunnel)| shown(&tunnel.state))
            .map(|(tunnel_name, tunnel)| {
                placed(
                    &tunnel.state,
                    tunnel
                        .view(config, clock, place, &self.wireguard, &self.state)
                        .map(move |message| {
                            VpnTunnelsMessage::Tunnel(tunnel_name.clone(), message)
                        }),
                )
            })
            .chain(
                self.connections
                    .iter()
                    .filter(|(_, connection)| shown(&connection.state))
                    .map(|(connection_name, connection)| {
                        placed(
                            &connection.state,
                            connection
                                .view(
                                    config,
                                    clock,
                                    place,
                                    &self.network_manager_vpns,
                                    &self.state,
                                )
                                .map(move |message| {
                                    VpnTunnelsMessage::Connection(connection_name.clone(), message)
                                }),
                        )
                    }),
            )
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, VpnTunnelsMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<VpnTunnelsMessage> {
        NodeAction::Batch(
            self.tunnels
                .iter_mut()
                .map(|(tunnel_name, tunnel)| {
                    tunnel_action(
                        tunnel_name,
                        tunnel.update(
                            WireguardTunnelMessage::State(message.clone()),
                            config,
                            clock,
                            &self.state,
                        ),
                    )
                })
                .chain(
                    self.connections
                        .iter_mut()
                        .map(|(connection_name, connection)| {
                            connection_action(
                                connection_name,
                                connection.update(
                                    VpnConnectionMessage::State(message.clone()),
                                    config,
                                    clock,
                                    &self.state,
                                ),
                            )
                        }),
                )
                .collect(),
        )
    }
}

impl PanelNode for VpnTunnelsGroup {
    type Message = VpnTunnelsMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, VpnTunnelsMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, VpnTunnelsMessage> {
            IconGlyph::from(Phosphor::ShieldCheck(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(Space::new())
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| PanelItem::new(icon_view(config)).group_view(&self.state, config))
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |state| state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: VpnTunnelsMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<VpnTunnelsMessage> {
        match message {
            VpnTunnelsMessage::Wireguard(delivery) => {
                self.wireguard.receive_push_polled(delivery, clock);
                self.reconcile_tunnels();
                NodeAction::None
            }
            VpnTunnelsMessage::NetworkManagerVpns(delivery) => {
                self.network_manager_vpns.receive_pushed(delivery);
                self.reconcile_connections();
                NodeAction::None
            }
            VpnTunnelsMessage::Tunnel(tunnel_name, message) => {
                let Some(tunnel) = self.tunnels.get_mut(&tunnel_name) else {
                    return NodeAction::None;
                };
                tunnel_action(
                    &tunnel_name,
                    tunnel.update(message, config, clock, &self.state),
                )
            }
            VpnTunnelsMessage::Connection(connection_name, message) => {
                let Some(connection) = self.connections.get_mut(&connection_name) else {
                    return NodeAction::None;
                };
                connection_action(
                    &connection_name,
                    connection.update(message, config, clock, &self.state),
                )
            }
            VpnTunnelsMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.system_bus.adopt(&message);

                self.restored.update(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            VpnTunnelsMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<VpnTunnelsMessage> {
        Subscription::batch(
            [
                self.system_bus
                    .subscription(|system_bus| {
                        push_polled_subscription(WireguardSource { system_bus })
                    })
                    .map(VpnTunnelsMessage::Wireguard),
                self.system_bus
                    .subscription(|system_bus| {
                        pushed_subscription(NetworkManagerVpnsSource { system_bus })
                    })
                    .map(VpnTunnelsMessage::NetworkManagerVpns),
            ]
            .into_iter()
            .chain(self.tunnels.iter().map(|(tunnel_name, tunnel)| {
                tunnel
                    .subscription(config, &self.state)
                    .with(tunnel_name.clone())
                    .map(|(tunnel_name, message)| VpnTunnelsMessage::Tunnel(tunnel_name, message))
            })),
        )
    }
}

impl VpnTunnelsGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::VpnTunnels.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let tunnel_card = self
            .tunnels
            .values()
            .find(|tunnel| tunnel.name() == *row)
            .map(|tunnel| tunnel.hover_card(config, clock, &self.wireguard, &self.state));
        let connection_card = self
            .connections
            .values()
            .find(|connection| connection.name() == *row)
            .map(|connection| {
                connection.hover_card(config, clock, &self.network_manager_vpns, &self.state)
            });
        tunnel_card.or(connection_card)
    }
}
