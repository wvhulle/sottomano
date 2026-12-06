use std::collections::BTreeMap;

use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, logged_failure_task, own_bus_snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::switch_nm_connection;
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{
        network_manager_proxies::NmConnectionSwitch,
        network_manager_vpn_connections::{NetworkManagerVpns, VpnConnection},
        wireguard_tunnels::{Tunnel, TunnelAddress, Wireguard},
    },
    system_protocol_clients::dbus_desktop_buses::DesktopBuses,
};
use sottomano_toml_config::Config;

use self::{vpn_connection_row::VpnConnectionRow, wireguard_tunnel_row::WireguardTunnelRow};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_routing::PanelMenusMessage,
};

mod vpn_connection_row;
mod wireguard_tunnel_row;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VpnTunnelsBusRequest {
    RefreshWireguard,
    RefreshPluginVpns,
}

#[derive(Default)]
pub struct VpnTunnelsGroup {
    wireguard: SubscribedSnapshot<Wireguard>,
    tunnel_address: BTreeMap<String, SubscribedSnapshot<TunnelAddress>>,
    network_manager_vpns: SubscribedSnapshot<NetworkManagerVpns>,
}

#[derive(Debug)]
pub enum VpnTunnelsMessage {
    Wireguard(SnapshotDelivery<Wireguard>),
    TunnelAddressFetched(String, SnapshotDelivery<TunnelAddress>),
    NetworkManagerVpns(SnapshotDelivery<NetworkManagerVpns>),
}

#[derive(Debug, Clone)]
pub enum VpnTunnelsInteraction {
    SwitchConnection(NmConnectionSwitch),
    OnBuses(VpnTunnelsBusRequest),
}

impl VpnTunnelsGroup {
    fn headline_sources() -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            own_bus_snapshot_subscription::<Wireguard, ()>((), |buses, ()| buses)
                .map(VpnTunnelsMessage::Wireguard),
            own_bus_snapshot_subscription::<NetworkManagerVpns, ()>((), |buses, ()| buses)
                .map(VpnTunnelsMessage::NetworkManagerVpns),
        ])
        .map(PanelMenusMessage::from)
    }

    pub fn on_buses(
        &mut self,
        request: VpnTunnelsBusRequest,
        buses: &DesktopBuses,
    ) -> Task<VpnTunnelsMessage> {
        match request {
            VpnTunnelsBusRequest::RefreshWireguard => {
                first_delivery::<Wireguard>(buses.clone()).map(VpnTunnelsMessage::Wireguard)
            }
            VpnTunnelsBusRequest::RefreshPluginVpns => {
                first_delivery::<NetworkManagerVpns>(buses.clone())
                    .map(VpnTunnelsMessage::NetworkManagerVpns)
            }
        }
    }

    pub fn update(&mut self, message: VpnTunnelsMessage, clock: Clock) -> Task<VpnTunnelsMessage> {
        match message {
            VpnTunnelsMessage::Wireguard(delivery) => self.wireguard.receive(delivery, clock),
            VpnTunnelsMessage::TunnelAddressFetched(interface, delivery) => {
                self.tunnel_address
                    .entry(interface)
                    .or_default()
                    .receive(delivery, clock);
            }
            VpnTunnelsMessage::NetworkManagerVpns(delivery) => {
                self.network_manager_vpns.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: VpnTunnelsInteraction) -> Task<VpnTunnelsMessage> {
        match interaction {
            VpnTunnelsInteraction::SwitchConnection(connection_switch) => {
                return logged_failure_task(
                    format!("NetworkManager VPN {connection_switch:?}"),
                    switch_nm_connection(connection_switch),
                );
            }
            VpnTunnelsInteraction::OnBuses(_) => {}
        }
        Task::none()
    }

    fn listed_tunnels(&self) -> impl Iterator<Item = &Tunnel> {
        self.wireguard
            .get()
            .into_iter()
            .flat_map(|wireguard| &wireguard.tunnels)
    }

    fn vpn_connections(&self) -> &[VpnConnection] {
        self.network_manager_vpns
            .get()
            .map_or(&[][..], |vpns| &vpns.connections)
    }
}

#[derive(Clone, Copy)]
pub struct VpnTunnelsGroupNode<'model> {
    pub vpn_tunnels: &'model VpnTunnelsGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> VpnTunnelsGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::VpnTunnels)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::VpnTunnels.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::VpnTunnels,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::VpnTunnels.title(),
                Phosphor::ShieldCheck(Weight::Regular).into(),
            ),
        )
    }
}

impl<'model> PanelNode<'model> for VpnTunnelsGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        VpnTunnelsGroup::headline_sources()
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let vpn_tunnels = self.vpn_tunnels;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        vpn_tunnels
            .tunnel_rows()
            .into_iter()
            .map(|indicator| Box::new(WireguardTunnelRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                vpn_tunnels
                    .vpn_connection_rows()
                    .into_iter()
                    .map(|indicator| {
                        Box::new(VpnConnectionRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
