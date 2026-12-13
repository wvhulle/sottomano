use corredo::data_tables::ColumnHeading;
use iced::alignment::Horizontal;
use sottomano_panel_nodes::group_indicators::indicator_drawing::ReadoutBadge;
use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table, headed_table,
        },
        keyed_record_table::TableRecord,
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        network_manager_proxies::LinkPhase,
        wireguard_tunnels::{
            Peer, PeerEndpoint, PeerLink, PeerTraffic, RouteScope, StatisticsAccess, TunnelRole,
        },
    },
};
use sottomano_toml_config::severity::Severity;

use crate::network_menu::vpn_tunnels_group::{Tunnel, TunnelAddress};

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

fn server_section(tunnel: &Tunnel, listen_port: u32) -> SectionBody {
    SectionBody::from(dictionary_table(
        [
            LabeledValue::new(tunnel.name.as_str(), "server"),
            LabeledValue::new("Listen port", listen_port.to_string()),
            clients_entry(tunnel),
        ]
        .into_iter()
        .chain(activity_entry(tunnel))
        .chain(statistics_entry(&tunnel.statistics_access)),
    ))
}

pub(super) fn server_clients_section<TunnelSource: Source>(
    tunnels: &LatestSourceValue<TunnelSource>,
    tunnel: &Tunnel,
) -> Option<Section> {
    let TunnelRole::Server { .. } = tunnel.role else {
        return None;
    };
    if tunnel.peers.is_empty() {
        return None;
    }
    Some(tunnels.titled_section("Clients", |_| {
        SectionBody::from(headed_table(
            [
                ColumnHeading::titled("Endpoint").align_x(Horizontal::Left),
                ColumnHeading::titled("Handshake"),
                ColumnHeading::titled("Received"),
                ColumnHeading::titled("Sent"),
            ],
            tunnel.peers.iter().map(peer_table_row),
        ))
    }))
}

fn client_section(tunnel: &Tunnel) -> SectionBody {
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
    SectionBody::from(dictionary_table(
        [LabeledValue::new(tunnel.name.as_str(), "client")]
            .into_iter()
            .chain(activity_entry(tunnel))
            .chain(peer_entries)
            .chain(statistics_entry(&tunnel.statistics_access)),
    ))
}

fn undetermined_section(tunnel: &Tunnel) -> SectionBody {
    SectionBody::from(dictionary_table(
        [LabeledValue::new(tunnel.name.as_str(), "tunnel")]
            .into_iter()
            .chain(statistics_entry(&tunnel.statistics_access)),
    ))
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

pub(super) fn tunnel_glyph(tunnel: &Tunnel) -> IconGlyph {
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
    glyph
}

pub(super) fn tunnel_state(tunnel: &Tunnel) -> StatusLook {
    match tunnel.tunnel_phase() {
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
    }
}

pub(super) fn tunnel_badge(tunnel: &Tunnel) -> ReadoutBadge {
    let connected_server_peers = match tunnel.role {
        TunnelRole::Server { .. } => tunnel.connected_peers(),
        TunnelRole::Client | TunnelRole::Undetermined => 0,
    };

    match connected_server_peers {
        0 => ReadoutBadge::Unbadged,
        count => ReadoutBadge::Counted(count),
    }
}

pub(super) fn tunnel_section(tunnel: &Tunnel) -> SectionBody {
    match tunnel.role {
        TunnelRole::Server { listen_port } => server_section(tunnel, listen_port),
        TunnelRole::Client => client_section(tunnel),
        TunnelRole::Undetermined => undetermined_section(tunnel),
    }
}

pub(super) fn tunnel_address_section(tunnel_address: &TunnelAddress) -> SectionBody {
    match tunnel_address {
        TunnelAddress::Assigned(tunnel_ip) => {
            SectionBody::from(dictionary_table([LabeledValue::new(
                "IP",
                tunnel_ip.as_str(),
            )]))
        }
        TunnelAddress::Unassigned => SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no tunnel address assigned".into()),
        },
    }
}
