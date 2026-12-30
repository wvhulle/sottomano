use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::ReadoutBadge,
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, Liveness, NodeAction,
        NodeGestures, NodeValue, PowerGlyph, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, source_subscription},
        clock::Clock,
    },
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::latest_source_value::LatestSourceValue,
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_text},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::switch_nm_connection;
use sottomano_system_readings::{
    Source,
    network_connectivity::wireguard_tunnels::{Tunnel, TunnelAddressSource, WireguardSource},
};
use sottomano_toml_config::Config;

use super::{
    VpnIndicatorMessage, VpnTunnelsGroup, VpnTunnelsInput,
    tunnel_cards::{
        server_clients_presence, server_clients_section, tunnel_address_section, tunnel_badge,
        tunnel_glyph, tunnel_section, tunnel_state,
    },
};

pub struct WireguardTunnel {
    pub state: ChildState,
    pub tunnel: Tunnel,
    pub tunnel_address: LatestSourceValue<TunnelAddressSource>,
    pub sections: BTreeMap<WireguardTunnelSection, SectionNode<WireguardTunnel>>,
    pub press_states: PressStates<WireguardTunnel, SwitchPosition>,
}

impl WireguardTunnel {
    pub(crate) fn listed_sections() -> BTreeMap<WireguardTunnelSection, SectionNode<WireguardTunnel>>
    {
        BTreeMap::from([
            (
                WireguardTunnelSection::Tunnel,
                SectionNode::<WireguardTunnel>::listed(
                    WireguardSource::NAME,
                    |node, input, _config, _clock| {
                        input.wireguard.section(|_| tunnel_section(&node.tunnel))
                    },
                ),
            ),
            (
                WireguardTunnelSection::Address,
                SectionNode::<WireguardTunnel>::listed(
                    TunnelAddressSource::NAME,
                    |node, _input, _config, _clock| {
                        node.tunnel_address.section(tunnel_address_section)
                    },
                ),
            ),
            (
                WireguardTunnelSection::Clients,
                SectionNode::<WireguardTunnel> {
                    title: "Clients",
                    presence: |node, _input| server_clients_presence(&node.tunnel),
                    draw: |node, input, _config, _clock| {
                        input
                            .wireguard
                            .section(|_| server_clients_section(&node.tunnel))
                    },
                },
            ),
        ])
    }

    pub(crate) fn listed_presses() -> PressStates<WireguardTunnel, SwitchPosition> {
        PressStates::<WireguardTunnel, SwitchPosition>::switched(
            |node, _input| switch_position(&node.tunnel),
            SwitchPressTexts {
                turns_on: "connect the tunnel",
                turns_off: "disconnect the tunnel",
            },
            |_node, position, _input, _config| GestureResponse::Switches {
                position,
                message: VpnIndicatorMessage::SwitchPressed { position },
            },
        )
    }
}

fn switch_position(tunnel: &Tunnel) -> PressOffer<SwitchPosition> {
    match tunnel.switch() {
        Some(tunnel_switch) => PressOffer::Offered(SwitchPosition::from(&tunnel_switch)),
        None => PressOffer::Unoffered,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WireguardTunnelSection {
    Tunnel,
    Address,
    Clients,
}

impl From<Tunnel> for WireguardTunnel {
    fn from(tunnel: Tunnel) -> Self {
        Self {
            state: ChildState::default(),
            tunnel,
            tunnel_address: LatestSourceValue::default(),
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for WireguardTunnel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.tunnel.name)
    }
}

impl Index<WireguardTunnelSection> for WireguardTunnel {
    type Output = SectionNode<WireguardTunnel>;

    fn index(&self, section: WireguardTunnelSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for WireguardTunnel {
    type ChildKey = WireguardTunnelSection;
    type Child = SectionNode<WireguardTunnel>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = VpnTunnelsInput<'parent>;
    type Message = VpnIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = WireguardTunnelSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<VpnTunnelsGroup> for WireguardTunnel {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        tunnel_glyph(&self.tunnel)
    }

    fn icon<'node>(
        &'node self,
        _input: VpnTunnelsInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, VpnIndicatorMessage> {
        status_glyph(
            tunnel_glyph(&self.tunnel),
            tunnel_state(&self.tunnel),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: VpnTunnelsInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, VpnIndicatorMessage> {
        NodeValue::from(input.wireguard).controlled_view(config, |_| {
            let switch = match switch_position(&self.tunnel) {
                PressOffer::Offered(position) => PowerGlyph::Switch(position),
                PressOffer::Unoffered => PowerGlyph::Absent,
            }
            .view(config);
            match tunnel_badge(&self.tunnel) {
                ReadoutBadge::Counted(connected_peers) => ControlledValue::Controlled {
                    reading: panel_text(&config.theme.font, format!("{connected_peers} connected"))
                        .into(),
                    control: switch,
                },
                ReadoutBadge::Unbadged => ControlledValue::Uncontrolled(switch),
            }
        })
    }

    fn update(
        &mut self,
        message: VpnIndicatorMessage,
        input: VpnTunnelsInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<VpnIndicatorMessage>> {
        match message {
            VpnIndicatorMessage::Address(delivery) => {
                self.tunnel_address.receive(delivery, clock);
                NodeAction::None
            }
            VpnIndicatorMessage::SwitchPressed { .. } => {
                let BusLink::Connected(system_bus) = input.system_bus else {
                    return NodeAction::None;
                };
                let Some(tunnel_switch) = self.tunnel.switch() else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    format!("NetworkManager VPN {tunnel_switch:?}"),
                    switch_nm_connection(system_bus.clone(), tunnel_switch),
                )
                .into()
            }
        }
    }

    fn reading_changed(
        &mut self,
        input: VpnTunnelsInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<VpnIndicatorMessage>> {
        let listed = input.wireguard.get().and_then(|wireguard| {
            wireguard
                .tunnels
                .iter()
                .find(|tunnel| tunnel.name == self.tunnel.name)
        });
        if let Some(tunnel) = listed {
            self.tunnel = tunnel.clone();
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: VpnTunnelsInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<VpnIndicatorMessage> {
        match liveness {
            Liveness::Open => input
                .system_bus
                .subscription(|system_bus| {
                    source_subscription(TunnelAddressSource {
                        system_bus,
                        tunnel_name: self.tunnel.interface.clone(),
                    })
                })
                .map(VpnIndicatorMessage::Address),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }

    fn gestures<'node>(
        &'node self,
        input: VpnTunnelsInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, VpnIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
