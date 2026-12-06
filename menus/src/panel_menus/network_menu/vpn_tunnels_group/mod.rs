use crate::group_indicators::panel_node::ErasedIndicator;
mod tunnel_cards;
use std::collections::BTreeMap;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, logged_failure_task, own_bus_snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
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

use self::{vpn_connection::VpnConnectionNode, wireguard_tunnel::WireguardTunnel};
use crate::group_indicators::{
    glyph_headline::GlyphHeadline,
    indicator_drawing::NodeIcon,
    panel_node::{ErasedNode, IndicatorGroup, PanelNode},
    subscribed_snapshot::SubscribedSnapshot,
};

mod vpn_connection;
mod wireguard_tunnel;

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

    pub(super) fn listed_tunnels(&self) -> impl Iterator<Item = &Tunnel> {
        self.wireguard
            .get()
            .into_iter()
            .flat_map(|wireguard| &wireguard.tunnels)
    }

    pub(super) fn vpn_connections(&self) -> &[VpnConnection] {
        self.network_manager_vpns
            .get()
            .map_or(&[][..], |vpns| &vpns.connections)
    }
}

impl<'model> PanelNode<'model> for &'model VpnTunnelsGroup {
    type Message = VpnTunnelsMessage;
    type Interaction = VpnTunnelsInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::VpnTunnels.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::ShieldCheck(Weight::Regular).into())
    }

    fn source(&self, _config: &Config) -> Subscription<VpnTunnelsMessage> {
        Subscription::batch([
            own_bus_snapshot_subscription::<Wireguard, ()>((), |buses, ()| buses)
                .map(VpnTunnelsMessage::Wireguard),
            own_bus_snapshot_subscription::<NetworkManagerVpns, ()>((), |buses, ()| buses)
                .map(VpnTunnelsMessage::NetworkManagerVpns),
        ])
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let vpn_tunnels = *self;
        vpn_tunnels
            .listed_tunnels()
            .map(|tunnel| {
                ErasedIndicator(WireguardTunnel {
                    vpn_tunnels,
                    tunnel,
                })
                .into()
            })
            .chain(vpn_tunnels.vpn_connections().iter().map(|connection| {
                ErasedIndicator(VpnConnectionNode {
                    vpn_tunnels,
                    connection,
                })
                .into()
            }))
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model VpnTunnelsGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::VpnTunnels)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::VpnTunnels.title()),
            status: StatusLook::default(),
        })
    }
}
