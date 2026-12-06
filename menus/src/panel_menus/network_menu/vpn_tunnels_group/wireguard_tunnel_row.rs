use iced::{Element, Subscription, alignment::Horizontal};
use sottomano_surfaces::{
    background_runtime::{background_work::own_bus_snapshot_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, dictionary_table, headed_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    network_connectivity::{
        network_manager_proxies::{LinkPhase, NmConnectionSwitch},
        wireguard_tunnels::{
            Peer, PeerEndpoint, PeerLink, PeerTraffic, RouteScope, StatisticsAccess, Tunnel,
            TunnelAddress, TunnelRole,
        },
    },
    system_protocol_clients::dbus_desktop_buses::OnBus,
};
use sottomano_toml_config::severity::Severity;

use super::{
    VpnTunnelsBusRequest, VpnTunnelsGroup, VpnTunnelsGroupNode, VpnTunnelsInteraction,
    VpnTunnelsMessage,
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        indicator_group_interaction::IndicatorGroupInteraction,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
        subscribed_snapshot::SubscribedSnapshot,
        toggle_control::SwitchPosition,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub(super) fn wireguard_tunnel_indicator<Message: Into<IndicatorGroupInteraction>>(
    tunnel: &Tunnel,
    on_switch: fn(NmConnectionSwitch) -> Message,
) -> GroupIndicator<'_> {
    let indicator = tunnel_indicator(tunnel);
    match tunnel.switch() {
        Some(wireguard_switch @ NmConnectionSwitch::Connect(_)) => indicator.on_switch_press(
            SwitchPosition::Off,
            "connect the tunnel",
            on_switch(wireguard_switch),
        ),
        Some(wireguard_switch @ NmConnectionSwitch::Disconnect(_)) => indicator.on_switch_press(
            SwitchPosition::On,
            "disconnect the tunnel",
            on_switch(wireguard_switch),
        ),
        None => indicator,
    }
}

fn endpoint_cell(endpoint: &PeerEndpoint) -> Option<ValueCell> {
    match endpoint {
        PeerEndpoint::At(address) => Some(address.as_str().into()),
        PeerEndpoint::Roaming => None,
    }
}

fn handshake_cell(traffic: PeerTraffic) -> Option<ValueCell> {
    match traffic {
        PeerTraffic::Exchanged(statistics) => Some(ValueCell::duration(statistics.handshake_ago)),
        PeerTraffic::NeverHandshaken => Some("never".into()),
        PeerTraffic::Unobserved => None,
    }
}

fn transfer_cells(traffic: PeerTraffic) -> Option<[ValueCell; 2]> {
    match traffic {
        PeerTraffic::Exchanged(statistics) => Some([
            Quantity::size(statistics.received).into(),
            Quantity::size(statistics.sent).into(),
        ]),
        PeerTraffic::NeverHandshaken | PeerTraffic::Unobserved => None,
    }
}

fn allowed_ips_text(peer: &Peer) -> String {
    if peer.allowed_ips.is_empty() {
        "no allowed IPs".to_owned()
    } else {
        peer.allowed_ips.join(", ")
    }
}

const PUBLIC_KEY_PREFIX_LENGTH: usize = 8;

fn peer_label(peer: &Peer) -> String {
    if peer.allowed_ips.is_empty() {
        let key_prefix: String = peer
            .public_key
            .chars()
            .take(PUBLIC_KEY_PREFIX_LENGTH)
            .collect();
        format!("{key_prefix}…")
    } else {
        peer.allowed_ips.join(", ")
    }
}

fn peer_table_row(peer: &Peer) -> TableRecord<4> {
    let [received, sent] =
        transfer_cells(peer.traffic).unwrap_or([ValueCell::Blank, ValueCell::Blank]);
    TableRecord::with_cells(
        peer_label(peer),
        [
            endpoint_cell(&peer.endpoint).unwrap_or(ValueCell::Blank),
            handshake_cell(peer.traffic).unwrap_or(ValueCell::Blank),
            received,
            sent,
        ],
    )
}

fn statistics_entry(statistics_access: &StatisticsAccess) -> Option<LabeledValue> {
    match statistics_access {
        StatisticsAccess::NeedsNetAdmin => {
            Some(LabeledValue::new("Peer stats", "need CAP_NET_ADMIN"))
        }
        StatisticsAccess::Unreadable(detail) => {
            Some(LabeledValue::new("Peer stats", detail.as_str()).level(Severity::Warning))
        }
        StatisticsAccess::TunnelDown | StatisticsAccess::Read => None,
    }
}

fn activity_entry(tunnel: &Tunnel) -> Option<LabeledValue> {
    match tunnel.tunnel_phase() {
        LinkPhase::Switching => Some(LabeledValue::new("State", "switching")),
        LinkPhase::Up => None,
        LinkPhase::Down => Some(LabeledValue::new("State", "not connected")),
    }
}

fn clients_entry(tunnel: &Tunnel) -> LabeledValue {
    let clients = match tunnel.statistics_access {
        StatisticsAccess::Read => format!(
            "{}/{} connected",
            tunnel.connected_peers(),
            tunnel.peers.len()
        ),
        StatisticsAccess::TunnelDown
        | StatisticsAccess::NeedsNetAdmin
        | StatisticsAccess::Unreadable(_) => format!("{} configured", tunnel.peers.len()),
    };
    LabeledValue::new("Clients", clients)
}

fn server_hover_card(tunnel: &Tunnel, listen_port: u32) -> Vec<Section> {
    let summary_section = Section::new(
        "Status",
        dictionary_table(
            [
                LabeledValue::new(tunnel.name.as_str(), "server"),
                LabeledValue::new("Listen port", listen_port.to_string()),
                clients_entry(tunnel),
            ]
            .into_iter()
            .chain(activity_entry(tunnel))
            .chain(statistics_entry(&tunnel.statistics_access)),
        ),
    );
    let peer_table = Section::new(
        "Clients",
        headed_table(
            [
                ColumnHeading::titled("Endpoint").align_x(Horizontal::Left),
                ColumnHeading::titled("Handshake"),
                ColumnHeading::titled("Received"),
                ColumnHeading::titled("Sent"),
            ],
            tunnel.peers.iter().map(peer_table_row),
        ),
    );
    vec![summary_section, peer_table]
}

fn client_hover_card(tunnel: &Tunnel) -> Vec<Section> {
    let peer_entries = tunnel.peers.iter().flat_map(|peer| {
        let transfer_entries =
            transfer_cells(peer.traffic)
                .into_iter()
                .flat_map(|[received, sent]| {
                    [
                        LabeledValue::new("Received", received),
                        LabeledValue::new("Sent", sent),
                    ]
                });
        [
            endpoint_cell(&peer.endpoint).map(|endpoint| LabeledValue::new("Server", endpoint)),
            Some(LabeledValue::new("Allowed IPs", allowed_ips_text(peer))),
            handshake_cell(peer.traffic).map(|handshake| LabeledValue::new("Handshake", handshake)),
        ]
        .into_iter()
        .flatten()
        .chain(transfer_entries)
    });
    vec![Section::new(
        "Status",
        dictionary_table(
            [LabeledValue::new(tunnel.name.as_str(), "client")]
                .into_iter()
                .chain(activity_entry(tunnel))
                .chain(peer_entries)
                .chain(statistics_entry(&tunnel.statistics_access)),
        ),
    )]
}

fn undetermined_hover_card(tunnel: &Tunnel) -> Vec<Section> {
    vec![Section::new(
        "Status",
        dictionary_table(
            [LabeledValue::new(tunnel.name.as_str(), "tunnel")]
                .into_iter()
                .chain(statistics_entry(&tunnel.statistics_access)),
        ),
    )]
}

fn client_state(tunnel: &Tunnel) -> StatusLook {
    match tunnel.statistics_access {
        StatisticsAccess::Read
            if tunnel
                .peers
                .iter()
                .any(|peer| peer.traffic.peer_link() == PeerLink::Connected) =>
        {
            StatusLook::default()
        }
        StatisticsAccess::Read => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        StatisticsAccess::TunnelDown
        | StatisticsAccess::NeedsNetAdmin
        | StatisticsAccess::Unreadable(_) => StatusLook::default(),
    }
}

fn server_state(tunnel: &Tunnel) -> StatusLook {
    match tunnel.statistics_access {
        StatisticsAccess::Read if tunnel.connected_peers() > 0 => StatusLook::default(),
        StatisticsAccess::Read => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        StatisticsAccess::TunnelDown
        | StatisticsAccess::NeedsNetAdmin
        | StatisticsAccess::Unreadable(_) => StatusLook::default(),
    }
}

pub(super) fn tunnel_indicator(tunnel: &Tunnel) -> GroupIndicator<'_> {
    let glyph: IconGlyph = match tunnel.role {
        TunnelRole::Server { .. } => Phosphor::HardDrives(Weight::Regular).into(),
        TunnelRole::Client
            if tunnel
                .peers
                .iter()
                .any(|peer| peer.route_scope() == RouteScope::AllTraffic) =>
        {
            Phosphor::GlobeHemisphereWest(Weight::Regular).into()
        }
        TunnelRole::Client => Phosphor::PlugsConnected(Weight::Regular).into(),
        TunnelRole::Undetermined => Phosphor::Path(Weight::Regular).into(),
    };
    let state = match tunnel.tunnel_phase() {
        LinkPhase::Switching => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        LinkPhase::Down => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        LinkPhase::Up => match tunnel.role {
            TunnelRole::Server { .. } => server_state(tunnel),
            TunnelRole::Client => client_state(tunnel),
            TunnelRole::Undetermined => StatusLook::default(),
        },
    };
    let connected_server_peers = match tunnel.role {
        TunnelRole::Server { .. } => tunnel.connected_peers(),
        TunnelRole::Client | TunnelRole::Undetermined => 0,
    };
    let badge = match connected_server_peers {
        0 => ReadoutBadge::Unbadged,
        count => ReadoutBadge::Counted(count),
    };
    GroupIndicator::glyph_only(tunnel.name.clone(), glyph)
        .with_status_look(state)
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Unlabeled,
            gauge: ReadoutGauge::Ungauged,
            badge,
        })
        .with_hover_card(Box::new(move |_| tunnel_hover_card(tunnel)))
}

pub(super) fn tunnel_hover_card(tunnel: &Tunnel) -> Vec<Section> {
    match tunnel.role {
        TunnelRole::Server { listen_port } => server_hover_card(tunnel, listen_port),
        TunnelRole::Client => client_hover_card(tunnel),
        TunnelRole::Undetermined => undetermined_hover_card(tunnel),
    }
}

fn tunnel_address_sections(tunnel_address: &TunnelAddress) -> Vec<Section> {
    let address_entries = match tunnel_address {
        TunnelAddress::Assigned(tunnel_ip) => vec![LabeledValue::new("IP", tunnel_ip.as_str())],
        TunnelAddress::Unassigned => Vec::new(),
    };
    vec![Section::new("Addresses", dictionary_table(address_entries))]
}

impl VpnTunnelsGroup {
    pub(super) fn tunnel_rows(&self) -> Vec<GroupIndicator<'_>> {
        self.listed_tunnels()
            .map(move |tunnel| {
                wireguard_tunnel_indicator(tunnel, VpnTunnelsInteraction::SwitchConnection)
                    .with_hover_card(Box::new(move |_| {
                        let mut sections =
                            self.wireguard.hover_card_with(tunnel_hover_card(tunnel));
                        sections.extend(
                            self.tunnel_address
                                .get(&tunnel.interface)
                                .unwrap_or(&SubscribedSnapshot::default())
                                .sections_described_by(tunnel_address_sections),
                        );
                        sections
                    }))
                    .with_section_source::<TunnelAddress>(move |_| {
                        own_bus_snapshot_subscription::<TunnelAddress, _>(
                            tunnel.interface.clone(),
                            |buses, inputs| OnBus { buses, inputs },
                        )
                        .with(tunnel.interface.clone())
                        .map(|(interface, delivery)| {
                            VpnTunnelsMessage::TunnelAddressFetched(interface, delivery)
                        })
                        .map(PanelMenusMessage::from)
                    })
                    .refreshed_by(VpnTunnelsInteraction::OnBuses(
                        VpnTunnelsBusRequest::RefreshWireguard,
                    ))
            })
            .collect()
    }
}

pub struct WireguardTunnelRow<'model> {
    pub group: VpnTunnelsGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for WireguardTunnelRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
