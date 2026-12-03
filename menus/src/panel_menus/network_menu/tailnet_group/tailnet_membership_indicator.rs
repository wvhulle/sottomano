use bytesize::ByteSize;
use chrono::{DateTime, TimeDelta, Utc};
use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::tailscale_status::{
        ADMIN_CONSOLE_URL, KeyExpiry, Peer, PeerPath, Tailscale, TailscaleSwitch,
    },
};
use sottomano_toml_config::severity::Severity;

use super::{TailnetGroup, TailnetInteraction};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    toggle_control::SwitchPosition,
};

pub(super) const TAILNET_MEMBERSHIP_GLYPH: Phosphor = Phosphor::Plugs(Weight::Regular);

const KEY_EXPIRY_WARNING_WINDOW: TimeDelta = TimeDelta::days(14);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyExpiryUrgency {
    ExpiresSoon,
    Distant,
}

fn key_expiry_urgency(key_expiry: KeyExpiry, now: DateTime<Utc>) -> KeyExpiryUrgency {
    match key_expiry {
        KeyExpiry::At(expires_at) if expires_at - now < KEY_EXPIRY_WARNING_WINDOW => {
            KeyExpiryUrgency::ExpiresSoon
        }
        KeyExpiry::At(_) | KeyExpiry::Disabled => KeyExpiryUrgency::Distant,
    }
}

fn key_expiry_entry(key_expiry: KeyExpiry, now: DateTime<Utc>) -> LabeledValue {
    match key_expiry {
        KeyExpiry::Disabled => LabeledValue::new("Key expires", "never"),
        KeyExpiry::At(expires_at) => {
            let expiry_severity = match key_expiry_urgency(key_expiry, now) {
                KeyExpiryUrgency::ExpiresSoon => Severity::Warning,
                KeyExpiryUrgency::Distant => Severity::Normal,
            };
            LabeledValue::new("Key expires", ValueCell::RelativeMoment(expires_at))
                .level(expiry_severity)
        }
    }
}

fn peer_path_text(path: &PeerPath) -> &'static str {
    match path {
        PeerPath::Direct => "direct",
        PeerPath::Relayed { .. } => "relayed",
        PeerPath::Idle => "idle",
    }
}

fn relay_region_cell(path: &PeerPath) -> ValueCell {
    match path {
        PeerPath::Relayed { region } => region.as_str().into(),
        PeerPath::Direct | PeerPath::Idle => ValueCell::Blank,
    }
}

fn transferred_bytes_cell(byte_count: u64) -> ValueCell {
    if byte_count == 0 {
        return ValueCell::Blank;
    }
    Quantity::size(ByteSize::b(byte_count)).into()
}

fn peer_table_row(peer: &Peer) -> TableRecord<7> {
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

pub(super) fn tailscale_indicator(tailscale: &Tailscale, clock: Clock) -> GroupIndicator<'_> {
    let state = match tailscale {
        Tailscale::Stopped => IndicatorState {
            activity: Activity::Off,
            severity: Severity::Normal,
        },
        Tailscale::Starting => IndicatorState {
            activity: Activity::Pending,
            severity: Severity::Normal,
        },
        Tailscale::Running(tailnet)
            if !tailnet.health_warnings.is_empty()
                || key_expiry_urgency(tailnet.key_expiry, clock.utc())
                    == KeyExpiryUrgency::ExpiresSoon =>
        {
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Warning,
            }
        }
        Tailscale::Running(_) => IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    };
    let badge = match tailscale {
        Tailscale::Running(tailnet) if !tailnet.online.is_empty() => {
            ReadoutBadge::Counted(tailnet.online.len())
        }
        Tailscale::Running(_) | Tailscale::Stopped | Tailscale::Starting => ReadoutBadge::Unbadged,
    };
    GroupIndicator::glyph_only(
        Tailscale::NAME,
        Phosphor::Plugs(Weight::Regular).into(),
        state,
    )
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Unlabeled,
        gauge: ReadoutGauge::Ungauged,
        badge,
    })
    .with_hover_card(Box::new(move |card_clock| {
        tailscale_hover_card(tailscale, card_clock)
    }))
}

pub(super) fn tailscale_hover_card(tailscale: &Tailscale, clock: Clock) -> Vec<Section> {
    let tailnet = match tailscale {
        Tailscale::Running(tailnet) => tailnet,
        Tailscale::Starting => {
            return vec![Section::new(
                "Status",
                dictionary_table([LabeledValue::new("Tailscale", "starting")]),
            )];
        }
        Tailscale::Stopped => {
            return vec![Section::new(
                "Status",
                dictionary_table([LabeledValue::new("Tailscale", "disconnected")]),
            )];
        }
    };
    let health_entries = tailnet
        .health_warnings
        .iter()
        .map(|warning| LabeledValue::new("Health", warning.as_str()).level(Severity::Warning));
    let summary_section = Section::new(
        "Status",
        dictionary_table(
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
            .chain([key_expiry_entry(tailnet.key_expiry, clock.utc())])
            .chain(health_entries),
        ),
    );
    let peer_table = Section::new(
        "Online peers",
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
            tailnet.online.iter().map(peer_table_row),
        )
        .without_blank_columns(ValueCell::is_blank),
    );
    vec![summary_section, peer_table]
}

impl TailnetGroup {
    fn membership_indicator<'view>(
        &'view self,
        membership_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        membership_row
            .on_right_press(
                "open the Tailscale admin console",
                TailnetInteraction::OpenAdminConsole,
            )
            .with_hover_card(Box::new(move |card_clock| {
                self.tailscale
                    .sections_described_by(|snapshot| tailscale_hover_card(snapshot, card_clock))
            }))
    }

    pub(super) fn membership_switch_indicator<'view>(
        &'view self,
        membership_row: GroupIndicator<'view>,
        tailscale: &Tailscale,
    ) -> GroupIndicator<'view> {
        let membership_indicator = self.membership_indicator(membership_row);
        match tailscale.switch() {
            TailscaleSwitch::Up => membership_indicator.on_switch_press(
                SwitchPosition::Off,
                "turn Tailscale on",
                TailnetInteraction::SwitchTailscale(TailscaleSwitch::Up),
            ),
            TailscaleSwitch::Down => membership_indicator.on_switch_press(
                SwitchPosition::On,
                "turn Tailscale off",
                TailnetInteraction::SwitchTailscale(TailscaleSwitch::Down),
            ),
        }
    }
}
