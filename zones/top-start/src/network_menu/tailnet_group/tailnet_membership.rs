use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use bytesize::ByteSize;
use chrono::TimeDelta;
use corredo::popovers::ControlledValue;
use iced::{Element, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        GestureResponse, IndexedIndicator, IndicatorNode, IndicatorState, NodeValue, PowerGlyph,
        PressStates, SectionNode,
        press_states::{PressNode, PressOffer},
    },
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    Source,
    network_connectivity::tailscale_status::{
        ADMIN_CONSOLE_URL, KeyExpiry, OnlinePeers, Peer, PeerPath, Tailscale, TailscaleSource,
        TailscaleSwitch,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{TailnetGroup, TailnetIndicatorMessage, TailnetInput, tailnet_presses::TailnetPress};

const KEY_EXPIRY_WARNING_WINDOW: TimeDelta = TimeDelta::days(14);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KeyExpiryUrgency {
    ExpiresSoon,
    Distant,
}

fn key_expiry_urgency(key_expiry: KeyExpiry, clock: Clock) -> KeyExpiryUrgency {
    match key_expiry {
        KeyExpiry::At(expires_at) if expires_at - clock.utc() < KEY_EXPIRY_WARNING_WINDOW => {
            KeyExpiryUrgency::ExpiresSoon
        }
        KeyExpiry::At(_) | KeyExpiry::Disabled => KeyExpiryUrgency::Distant,
    }
}

fn key_expiry_entry(key_expiry: KeyExpiry, urgency: KeyExpiryUrgency) -> LabeledValue {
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

fn tailscale_section(tailscale: &Tailscale, clock: Clock) -> SectionBody {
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

fn online_peers_section(online: &OnlinePeers) -> SectionBody {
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

fn membership_status_look(
    tailscale: &LatestSourceValue<TailscaleSource>,
    clock: Clock,
) -> StatusLook {
    match tailscale.get() {
        Some(Tailscale::Stopped) => StatusLook {
            activity: Activity::Off,
            ..StatusLook::default()
        },
        Some(Tailscale::Starting) => StatusLook {
            activity: Activity::Pending,
            ..StatusLook::default()
        },
        Some(Tailscale::Running(tailnet))
            if !tailnet.health_warnings.is_empty()
                || key_expiry_urgency(tailnet.key_expiry, clock)
                    == KeyExpiryUrgency::ExpiresSoon =>
        {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        }
        Some(Tailscale::Running(_)) | None => StatusLook::default(),
    }
}

fn tailscale_position(tailscale: &Tailscale) -> SwitchPosition {
    match tailscale.switch() {
        TailscaleSwitch::Up => SwitchPosition::Off,
        TailscaleSwitch::Down => SwitchPosition::On,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MembershipPressState {
    Unread,
    Switchable(SwitchPosition),
}

fn admin_console_press() -> PressNode<TailscaleMembership, MembershipPressState, TailnetGroup> {
    PressNode {
        gesture: MouseGesture::RightClick,
        does: "open the Tailscale admin console",
        respond: |_node, _state, _input, _config| {
            GestureResponse::Sends(TailnetIndicatorMessage::Press(
                TailnetPress::OpenAdminConsole,
            ))
        },
    }
}

pub struct TailscaleMembership;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TailscaleMembershipSection {
    Tailnet,
    OnlinePeers,
}

pub fn tailscale_membership_indicator() -> IndexedIndicator<
    TailscaleMembership,
    TailscaleMembershipSection,
    MembershipPressState,
    TailnetGroup,
> {
    IndexedIndicator {
        node: TailscaleMembership,
        sections: BTreeMap::from([
            (
                TailscaleMembershipSection::Tailnet,
                SectionNode::<TailscaleMembership, TailnetGroup>::listed(
                    TailscaleSource::NAME,
                    |_node, input, _config, clock| {
                        input
                            .tailscale
                            .section(|tailscale| tailscale_section(tailscale, clock))
                    },
                ),
            ),
            (
                TailscaleMembershipSection::OnlinePeers,
                SectionNode::<TailscaleMembership, TailnetGroup>::listed(
                    "Online peers",
                    |_node, input, _config, _clock| {
                        input.tailscale.section(|tailscale| {
                            online_peers_section(&OnlinePeers::from(tailscale))
                        })
                    },
                ),
            ),
        ]),
        press_states: PressStates {
            current: |_node, input| {
                PressOffer::Offered(match input.tailscale.get() {
                    Some(tailscale) => {
                        MembershipPressState::Switchable(tailscale_position(tailscale))
                    }
                    None => MembershipPressState::Unread,
                })
            },
            presses: BTreeMap::from([
                (MembershipPressState::Unread, vec![admin_console_press()]),
                (
                    MembershipPressState::Switchable(SwitchPosition::On),
                    vec![
                        PressNode {
                            gesture: MouseGesture::LeftClick,
                            does: "turn Tailscale off",
                            respond: |_node, _state, _input, _config| GestureResponse::Switches {
                                position: SwitchPosition::On,
                                message: TailnetIndicatorMessage::Press(
                                    TailnetPress::SwitchTailscale(TailscaleSwitch::Down),
                                ),
                            },
                        },
                        admin_console_press(),
                    ],
                ),
                (
                    MembershipPressState::Switchable(SwitchPosition::Off),
                    vec![
                        PressNode {
                            gesture: MouseGesture::LeftClick,
                            does: "turn Tailscale on",
                            respond: |_node, _state, _input, _config| GestureResponse::Switches {
                                position: SwitchPosition::Off,
                                message: TailnetIndicatorMessage::Press(
                                    TailnetPress::SwitchTailscale(TailscaleSwitch::Up),
                                ),
                            },
                        },
                        admin_console_press(),
                    ],
                ),
            ]),
        },
    }
}

impl Display for TailscaleMembership {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(TailscaleSource::NAME)
    }
}

impl IndicatorNode<TailnetGroup> for TailscaleMembership {
    fn icon<'node>(
        &'node self,
        input: TailnetInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, TailnetIndicatorMessage> {
        status_glyph(
            Phosphor::Plugs(Weight::Regular).into(),
            membership_status_look(input.tailscale, clock),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: TailnetInput<'node>,
        _state: &IndicatorState,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, TailnetIndicatorMessage> {
        NodeValue::from(input.tailscale).controlled_view(config, |tailscale_status| {
            let switch = PowerGlyph::Switch(tailscale_position(tailscale_status)).view(config);
            match tailscale_status {
                Tailscale::Running(tailnet) if !tailnet.online.is_empty() => {
                    ControlledValue::Controlled {
                        reading: panel_text(
                            &config.theme.font,
                            format!("{} online", tailnet.online.len()),
                        )
                        .into(),
                        control: switch,
                    }
                }
                Tailscale::Running(_) | Tailscale::Stopped | Tailscale::Starting => {
                    ControlledValue::Uncontrolled(switch)
                }
            }
        })
    }
}
