use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, logged_failure_task, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_fetched_snapshot::HoverFetchedSnapshot,
    indicator_group_identity::IndicatorGroupFamily,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_commands::network_connectivity::network_manager_activations::switch_nm_connection;
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{
        network_manager_proxies::NmConnectionSwitch,
        network_manager_vpn_connections::{NetworkManagerVpns, VpnConnection},
        wireguard_tunnels::{Tunnel, TunnelAddress, Wireguard},
    },
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_group_content::{
            IndicatorGroupContent, IndicatorGroupExpansion, IndicatorGroupExpansionMessage,
            IndicatorListing,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    group_menus::group_source_demand::GroupSourceDemand,
};

mod vpn_connection_indicator;
mod wireguard_tunnel_indicator;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VpnTunnelsBusRequest {
    StartTunnelAddressFetch(String),
    RefreshWireguard,
    RefreshPluginVpns,
}

#[derive(Default)]
pub struct VpnTunnelsGroup {
    wireguard: SubscribedSnapshot<Wireguard>,
    tunnel_address: HoverFetchedSnapshot<TunnelAddress>,
    network_manager_vpns: SubscribedSnapshot<NetworkManagerVpns>,
    expansion: IndicatorGroupExpansion,
}

#[derive(Debug)]
pub enum VpnTunnelsMessage {
    Wireguard(SnapshotDelivery<Wireguard>),
    TunnelAddressFetched(SnapshotDelivery<TunnelAddress>),
    NetworkManagerVpns(SnapshotDelivery<NetworkManagerVpns>),
}

#[derive(Debug, Clone)]
pub enum VpnTunnelsInteraction {
    Expansion(IndicatorGroupExpansionMessage),
    SwitchConnection(NmConnectionSwitch),
    StopHoverFetches,
    OnBuses(VpnTunnelsBusRequest),
}

impl VpnTunnelsGroup {
    pub fn collapse(&mut self) {
        self.expansion.collapse();
    }

    pub fn subscription(
        &self,
        buses: &DesktopBuses,
        demand: &GroupSourceDemand,
    ) -> Subscription<VpnTunnelsMessage> {
        demand.while_headline_shown(Subscription::batch([
            snapshot_subscription::<Wireguard>(buses.clone()).map(VpnTunnelsMessage::Wireguard),
            snapshot_subscription::<NetworkManagerVpns>(buses.clone())
                .map(VpnTunnelsMessage::NetworkManagerVpns),
        ]))
    }

    pub fn on_buses(
        &mut self,
        request: VpnTunnelsBusRequest,
        config: &Config,
        buses: &DesktopBuses,
        clock: Clock,
    ) -> Task<VpnTunnelsMessage> {
        match request {
            VpnTunnelsBusRequest::StartTunnelAddressFetch(interface) => {
                self.tunnel_address.start_hover_fetch(
                    OnBus {
                        buses: buses.clone(),
                        inputs: interface,
                    },
                    VpnTunnelsMessage::TunnelAddressFetched,
                    config,
                    clock,
                )
            }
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
            VpnTunnelsMessage::TunnelAddressFetched(delivery) => {
                self.tunnel_address.receive(delivery, clock);
            }
            VpnTunnelsMessage::NetworkManagerVpns(delivery) => {
                self.network_manager_vpns.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: VpnTunnelsInteraction) -> Task<VpnTunnelsMessage> {
        match interaction {
            VpnTunnelsInteraction::Expansion(expansion_message) => {
                self.expansion.update(expansion_message);
            }
            VpnTunnelsInteraction::SwitchConnection(connection_switch) => {
                return logged_failure_task(
                    format!("NetworkManager VPN {connection_switch:?}"),
                    switch_nm_connection(connection_switch),
                );
            }
            VpnTunnelsInteraction::StopHoverFetches => {
                self.tunnel_address.stop();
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

    pub fn group_content(&self) -> IndicatorGroupContent<'_> {
        IndicatorGroupContent::expandable(
            IndicatorGroupFamily::VpnTunnels,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::VpnTunnels.title(),
                Phosphor::ShieldCheck(Weight::Regular).into(),
                IndicatorState {
                    activity: Activity::On,
                    severity: Severity::Normal,
                },
            ),
            &self.expansion,
            VpnTunnelsInteraction::Expansion,
            [
                IndicatorListing::Listed(self.tunnel_rows()),
                IndicatorListing::Listed(self.vpn_connection_rows()),
            ]
            .into_iter()
            .collect(),
        )
    }
}
