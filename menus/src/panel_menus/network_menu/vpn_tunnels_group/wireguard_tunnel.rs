use sottomano_surfaces::{
    background_runtime::{background_work::own_bus_snapshot_subscription, clock::Clock},
    hover_cards::MouseGesture,
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::{
        network_manager_proxies::NmConnectionSwitch,
        wireguard_tunnels::{Tunnel, TunnelAddress},
    },
    system_protocol_clients::dbus_desktop_buses::OnBus,
};
use sottomano_toml_config::Config;

use super::{
    VpnTunnelsBusRequest, VpnTunnelsGroup, VpnTunnelsInteraction, VpnTunnelsMessage,
    tunnel_cards::tunnel_address_sections,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Press, Refresh, SharedSource},
        toggle_control::SwitchPosition,
    },
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::vpn_tunnels_group::{
            Wireguard,
            tunnel_cards::{tunnel_badge, tunnel_glyph, tunnel_hover_card, tunnel_state},
        },
    },
};

pub struct WireguardTunnel<'model> {
    pub vpn_tunnels: &'model VpnTunnelsGroup,
    pub tunnel: &'model Tunnel,
}

impl<'model> PanelNode<'model> for WireguardTunnel<'model> {
    type Message = VpnTunnelsMessage;
    type Interaction = VpnTunnelsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::Named(self.tunnel.name.clone().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(tunnel_glyph(self.tunnel))
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let tunnel = self.tunnel;
        self.vpn_tunnels
            .wireguard
            .hover_card_with(tunnel_hover_card(tunnel))
            .into_iter()
            .chain(
                self.vpn_tunnels
                    .tunnel_address
                    .get(&tunnel.interface)
                    .map(|tunnel_address| {
                        tunnel_address.sections_described_by(tunnel_address_sections)
                    })
                    .unwrap_or_default(),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(TunnelAddress::NAME, move || {
                own_bus_snapshot_subscription::<TunnelAddress, _>(
                    tunnel.interface.clone(),
                    |buses, inputs| OnBus { buses, inputs },
                )
                .with(tunnel.interface.clone())
                .map(|(interface, delivery)| {
                    VpnTunnelsMessage::TunnelAddressFetched(interface, delivery)
                })
                .map(PanelMenusMessage::from)
            })])
            .collect()
    }
}

impl<'model> Indicator<'model> for WireguardTunnel<'model> {
    type Reading = Wireguard;

    fn reading(&self) -> Held<'model, Wireguard> {
        Held::from(&self.vpn_tunnels.wireguard)
    }

    fn readout(
        &self,
        _wireguard: &'model Wireguard,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            badge: tunnel_badge(self.tunnel),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _wireguard: &'model Wireguard,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::new(self.tunnel.name.clone(), tunnel_state(self.tunnel))
    }

    fn pressed(
        &self,
        _wireguard: &'model Wireguard,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, VpnTunnelsInteraction> {
        match (gesture, self.tunnel.switch()) {
            (MouseGesture::LeftClick, Some(wireguard_switch @ NmConnectionSwitch::Connect(_))) => {
                Press::Switches {
                    position: SwitchPosition::Off,
                    does: "connect the tunnel",
                    interaction: VpnTunnelsInteraction::SwitchConnection(wireguard_switch),
                }
            }
            (
                MouseGesture::LeftClick,
                Some(wireguard_switch @ NmConnectionSwitch::Disconnect(_)),
            ) => Press::Switches {
                position: SwitchPosition::On,
                does: "disconnect the tunnel",
                interaction: VpnTunnelsInteraction::SwitchConnection(wireguard_switch),
            },
            _ => Press::Inert,
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<VpnTunnelsMessage, VpnTunnelsInteraction> {
        Refresh::Interaction(VpnTunnelsInteraction::OnBuses(
            VpnTunnelsBusRequest::RefreshWireguard,
        ))
    }
}
