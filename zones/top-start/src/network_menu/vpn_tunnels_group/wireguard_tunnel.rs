use std::{iter::once, sync::Arc};

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::badged,
    node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, Liveness,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, NodeValue, PanelItem, PanelNode,
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, pushed_subscription},
        clock::Clock,
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, shown_hover_card::HoverCard},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{engaged_looks::status_glyph, menu_row_metrics::menu_metrics},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::switch_nm_connection;
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_proxies::NmConnectionSwitch,
        wireguard_tunnels::{Tunnel, TunnelAddress, Wireguard},
    },
    system_protocol_clients::dbus_desktop_buses::{OnBus, SystemBus},
};
use sottomano_toml_config::Config;

use super::tunnel_cards::{
    server_clients_section, tunnel_address_section, tunnel_badge, tunnel_glyph, tunnel_section,
    tunnel_state,
};

pub struct WireguardTunnel {
    pub tunnel: Tunnel,
    pub tunnel_address: LatestSourceValue<TunnelAddress>,
    pub state: IndicatorState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WireguardTunnelMessage {
    Switch(NmConnectionSwitch),
    Address(Result<Arc<TunnelAddress>, <TunnelAddress as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WireguardTunnelMessage {
    fn from(message: NodeStateMessage) -> Self {
        WireguardTunnelMessage::State(message)
    }
}

impl WireguardTunnel {
    #[must_use]
    pub fn row_name(tunnel: &Tunnel) -> NodeName {
        NodeName::Named(tunnel.name.clone().into())
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, WireguardTunnelMessage> {
        status_glyph(
            tunnel_glyph(&self.tunnel),
            tunnel_state(&self.tunnel),
            config.theme.font.icon_size_px,
        )
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        wireguard: &'node LatestSourceValue<Wireguard>,
        gestures: &NodeGestures<'node, WireguardTunnelMessage>,
    ) -> Element<'node, WireguardTunnelMessage> {
        NodeValue::from(wireguard).view(config, |_| {
            badged(
                config,
                gestures.power_glyph().view(config),
                tunnel_badge(&self.tunnel),
                tunnel_state(&self.tunnel),
            )
        })
    }
}

impl PanelNode for WireguardTunnel {
    type Message = WireguardTunnelMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<Wireguard>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, WireguardTunnelMessage> {
        NodeGestures {
            gestures: match self.tunnel.switch() {
                Some(tunnel_switch @ NmConnectionSwitch::Connect(_)) => vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "connect the tunnel".into(),
                    response: GestureResponse::Switches {
                        position: SwitchPosition::Off,
                        message: WireguardTunnelMessage::Switch(tunnel_switch),
                    },
                }],
                Some(tunnel_switch @ NmConnectionSwitch::Disconnect(_)) => vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "disconnect the tunnel".into(),
                    response: GestureResponse::Switches {
                        position: SwitchPosition::On,
                        message: WireguardTunnelMessage::Switch(tunnel_switch),
                    },
                }],
                None => Vec::new(),
            },
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WireguardTunnelMessage> {
        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config))
                        .value(self.value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    self.icon_view(config),
                    self.value_view(config, from_parent, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent, &gestures),
        }
    }

    fn update(
        &mut self,
        message: WireguardTunnelMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WireguardTunnelMessage> {
        match message {
            WireguardTunnelMessage::Switch(tunnel_switch) => {
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    format!("NetworkManager VPN {tunnel_switch:?}"),
                    switch_nm_connection(system_bus.clone(), tunnel_switch),
                )
                .into()
            }
            WireguardTunnelMessage::Address(delivery) => {
                self.tunnel_address.receive_pushed(delivery);
                NodeAction::None
            }
            WireguardTunnelMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        parent_state: Self::ParentState<'_>,
    ) -> Subscription<WireguardTunnelMessage> {
        match self.state.liveness(parent_state) {
            Liveness::Open => self
                .system_bus
                .subscription(|bus| {
                    let subscription_key = self.tunnel.interface.clone();
                    let inputs = subscription_key.clone();
                    pushed_subscription::<TunnelAddress>(OnBus { bus, inputs })
                        .with(subscription_key)
                })
                .map(|(_, delivery)| WireguardTunnelMessage::Address(delivery)),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}

impl CardedNode for WireguardTunnel {
    fn name(&self) -> NodeName {
        Self::row_name(&self.tunnel)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let wireguard = from_parent;
        let sections: Vec<Section> = {
            once(wireguard.section(|_| tunnel_section(&self.tunnel)))
                .chain(once(self.tunnel_address.section(tunnel_address_section)))
                .chain(server_clients_section(wireguard, &self.tunnel))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
