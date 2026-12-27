use bytesize::ByteSize;
use chrono::TimeDelta;
use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::simple_icons::SimpleIcon,
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::network_connectivity::tailscale_status::{
    ADMIN_CONSOLE_URL, KeyExpiry, OnlinePeers, Peer, PeerPath, Tailscale,
};
use sottomano_toml_config::severity::Severity;

pub(super) const KEY_EXPIRY_WARNING_WINDOW: TimeDelta = TimeDelta::days(14);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeyExpiryUrgency {
    ExpiresSoon,
    Distant,
}

pub(super) fn key_expiry_urgency(key_expiry: KeyExpiry, clock: Clock) -> KeyExpiryUrgency {
    match key_expiry {
        KeyExpiry::At(expires_at) if expires_at - clock.utc() < KEY_EXPIRY_WARNING_WINDOW => {
            KeyExpiryUrgency::ExpiresSoon
        }
        KeyExpiry::At(_) | KeyExpiry::Disabled => KeyExpiryUrgency::Distant,
    }
}

pub(super) fn key_expiry_entry(key_expiry: KeyExpiry, urgency: KeyExpiryUrgency) -> LabeledValue {
    match key_expiry {
        KeyExpiry::Disabled => LabeledValue::new("Key expires", "never"),
        KeyExpiry::At(expires_at) => {
            let expiry_severity = match urgency {
                KeyExpiryUrgency::ExpiresSoon => Severity::Warning,
                KeyExpiryUrgency::Distant => Severity::Normal,
            };
            LabeledValue::new("Key expires", ValueCell::RelativeMoment(expires_at))
                .level(expiry_severity)
        }
    }
}

pub(super) fn peer_path_text(path: &PeerPath) -> &'static str {
    match path {
        PeerPath::Direct => "direct",
        PeerPath::Relayed { .. } => "relayed",
        PeerPath::Idle => "idle",
    }
}

pub(super) fn relay_region_cell(path: &PeerPath) -> ValueCell {
    match path {
        PeerPath::Relayed { region } => region.as_str().into(),
        PeerPath::Direct | PeerPath::Idle => ValueCell::Blank,
    }
}

pub(super) fn transferred_bytes_cell(byte_count: u64) -> ValueCell {
    if byte_count == 0 {
        return ValueCell::Blank;
    }
    Quantity::size(ByteSize::b(byte_count)).into()
}

pub(super) fn peer_table_row(peer: &Peer) -> TableRecord<7> {
    TableRecord::with_cells(
        peer.name.as_str(),
        [
            peer.ip.as_str().into(),
            peer.os.as_str().into(),
            peer.tags.join(", ").into(),
            peer_path_text(&peer.path).into(),
            relay_region_cell(&peer.path),
            transferred_bytes_cell(peer.received_bytes),
            transferred_bytes_cell(peer.sent_bytes),
        ],
    )
}

pub(super) fn tailscale_section(tailscale: &Tailscale, clock: Clock) -> SectionBody {
    let tailnet = match tailscale {
        Tailscale::Running(tailnet) => tailnet,
        Tailscale::Starting => {
            return SectionBody::from(dictionary_table([LabeledValue::new(
                "Tailscale",
                "starting",
            )]));
        }
        Tailscale::Stopped => {
            return SectionBody::from(dictionary_table([LabeledValue::new(
                "Tailscale",
                "disconnected",
            )]));
        }
    };
    let health_entries = tailnet
        .health_warnings
        .iter()
        .map(|warning| LabeledValue::new("Health", warning.as_str()).level(Severity::Warning));
    SectionBody::from(dictionary_table(
        [
            LabeledValue::new("Tailscale", "connected"),
            LabeledValue::new("Tailnet", tailnet.tailnet_name.as_str()),
            LabeledValue::new(
                "Dashboard",
                ValueCell::BrandedLink {
                    label: "Admin console".to_owned(),
                    url: ADMIN_CONSOLE_URL.to_owned(),
                    glyph: SimpleIcon::Tailscale.into(),
                },
            ),
            LabeledValue::new("Self", tailnet.own_node.name.as_str()),
            LabeledValue::new("IP", tailnet.own_node.ip.as_str()),
            LabeledValue::new(
                "Peers",
                format!("{}/{} online", tailnet.online.len(), tailnet.total_peers),
            ),
        ]
        .into_iter()
        .chain([key_expiry_entry(
            tailnet.key_expiry,
            key_expiry_urgency(tailnet.key_expiry, clock),
        )])
        .chain(health_entries),
    ))
}

pub(super) fn online_peers_section(online: &OnlinePeers) -> SectionBody {
    if online.peers.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no peers online".into()),
        };
    }
    SectionBody::from(
        headed_table(
            [
                ColumnHeading::titled("IP").align_x(Horizontal::Left),
                ColumnHeading::titled("OS").align_x(Horizontal::Left),
                ColumnHeading::titled("Tags").align_x(Horizontal::Left),
                ColumnHeading::titled("Path").align_x(Horizontal::Left),
                ColumnHeading::titled("Relay").align_x(Horizontal::Left),
                ColumnHeading::titled("Received"),
                ColumnHeading::titled("Sent"),
            ],
            online.peers.iter().map(peer_table_row),
        )
        .without_blank_columns(ValueCell::is_blank),
    )
}
