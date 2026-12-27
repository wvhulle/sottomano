use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::ReadoutBadge,
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndexedIndicator, IndicatorNode,
        IndicatorState, Liveness, NodeAction, NodeValue, PowerGlyph, PressStates, SectionNode,
        press_states::{PressOffer, SwitchPressTexts},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, source_subscription},
        clock::Clock,
    },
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
    pub tunnel: Tunnel,
    pub tunnel_address: LatestSourceValue<TunnelAddressSource>,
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

pub fn wireguard_tunnel_indicator(
    tunnel: Tunnel,
) -> IndexedIndicator<WireguardTunnel, WireguardTunnelSection, SwitchPosition, VpnTunnelsGroup> {
    IndexedIndicator {
        node: WireguardTunnel {
            tunnel,
            tunnel_address: LatestSourceValue::default(),
        },
        sections: BTreeMap::from([
            (
                WireguardTunnelSection::Tunnel,
                SectionNode::<WireguardTunnel, VpnTunnelsGroup>::listed(
                    WireguardSource::NAME,
                    |node, input, _config, _clock| {
                        input.wireguard.section(|_| tunnel_section(&node.tunnel))
                    },
                ),
            ),
            (
                WireguardTunnelSection::Address,
                SectionNode::<WireguardTunnel, VpnTunnelsGroup>::listed(
                    TunnelAddressSource::NAME,
                    |node, _input, _config, _clock| {
                        node.tunnel_address.section(tunnel_address_section)
                    },
                ),
            ),
            (
                WireguardTunnelSection::Clients,
                SectionNode::<WireguardTunnel, VpnTunnelsGroup> {
                    title: "Clients",
                    presence: |node, _input| server_clients_presence(&node.tunnel),
                    draw: |node, input, _config, _clock| {
                        input
                            .wireguard
                            .section(|_| server_clients_section(&node.tunnel))
                    },
                },
            ),
        ]),
        press_states: PressStates::switched(
            |node, _input| switch_position(&node.tunnel),
            SwitchPressTexts {
                turns_on: "connect the tunnel",
                turns_off: "disconnect the tunnel",
            },
            |_node, position, _input, _config| GestureResponse::Switches {
                position,
                message: VpnIndicatorMessage::SwitchPressed { position },
            },
        ),
    }
}

impl Display for WireguardTunnel {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.tunnel.name)
    }
}

impl IndicatorNode<VpnTunnelsGroup> for WireguardTunnel {
    fn icon<'node>(
        &'node self,
        _input: VpnTunnelsInput<'node>,
        _state: &IndicatorState,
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
        _state: &IndicatorState,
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
        _state: &mut ChildState,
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
        _state: &mut ChildState,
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
}
