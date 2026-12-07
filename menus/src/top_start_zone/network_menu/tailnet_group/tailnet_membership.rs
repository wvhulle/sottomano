use bytesize::ByteSize;
use chrono::TimeDelta;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, alignment::Horizontal, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    network_connectivity::tailscale_status::{
        ADMIN_CONSOLE_URL, KeyExpiry, Peer, PeerPath, Tailscale, TailscaleSwitch,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{
    TailnetReadings,
    tailnet_presses::{TailnetPress, TailnetRowMessage},
};
use crate::group_indicators::{
    indicator_drawing::{ReadoutBadge, badged},
    node_tree::{
        GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture,
        NodeGestures, NodePlace, NodeValue, PanelItem, PanelNode, PlacedReading,
    },
    toggle_control::SwitchPosition,
};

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

fn tailscale_hover_card(tailscale: &Tailscale, clock: Clock) -> Vec<Section> {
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
            .chain([key_expiry_entry(
                tailnet.key_expiry,
                key_expiry_urgency(tailnet.key_expiry, clock),
            )])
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
    if tailnet.online.is_empty() {
        return vec![summary_section];
    }
    vec![summary_section, peer_table]
}

pub struct TailscaleMembership {
    pub state: IndicatorState,
}

fn membership_status_look(readings: &TailnetReadings, clock: Clock) -> StatusLook {
    match readings.tailscale.get() {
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

impl TailscaleMembership {
    pub const NAME: &str = Tailscale::NAME;
}

impl PanelNode for TailscaleMembership {
    type Message = TailnetRowMessage;
    type Input<'input> = PlacedReading<'input, TailnetReadings>;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: PlacedReading<'node, TailnetReadings>,
    ) -> NodeGestures<'node, TailnetRowMessage> {
        let readings = input.reading;
        let switch = readings
            .tailscale
            .get()
            .map(|tailscale| match tailscale.switch() {
                TailscaleSwitch::Up => NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "turn Tailscale on".into(),
                    response: GestureResponse::Switches {
                        position: SwitchPosition::Off,
                        message: TailnetRowMessage::Press(TailnetPress::SwitchTailscale(
                            TailscaleSwitch::Up,
                        )),
                    },
                },
                TailscaleSwitch::Down => NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "turn Tailscale off".into(),
                    response: GestureResponse::Switches {
                        position: SwitchPosition::On,
                        message: TailnetRowMessage::Press(TailnetPress::SwitchTailscale(
                            TailscaleSwitch::Down,
                        )),
                    },
                },
            });
        NodeGestures {
            gestures: switch
                .into_iter()
                .chain([NodeGesture {
                    gesture: MouseGesture::RightClick,
                    does: "open the Tailscale admin console".into(),
                    response: GestureResponse::Sends(TailnetRowMessage::Press(
                        TailnetPress::OpenAdminConsole,
                    )),
                }])
                .collect(),
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: PlacedReading<'node, TailnetReadings>,
    ) -> Element<'node, TailnetRowMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node TailnetReadings,
            clock: Clock,
            gestures: &NodeGestures<'node, TailnetRowMessage>,
        ) -> Element<'node, TailnetRowMessage> {
            NodeValue::from(&readings.tailscale).view(config, |tailscale| {
                let badge = match tailscale {
                    Tailscale::Running(tailnet) if !tailnet.online.is_empty() => {
                        ReadoutBadge::Counted(tailnet.online.len())
                    }
                    Tailscale::Running(_) | Tailscale::Stopped | Tailscale::Starting => {
                        ReadoutBadge::Unbadged
                    }
                };
                badged(
                    config,
                    gestures.power_glyph().view(config),
                    badge,
                    membership_status_look(readings, clock),
                )
            })
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &TailnetReadings,
            clock: Clock,
        ) -> Element<'node, TailnetRowMessage> {
            status_glyph(
                Phosphor::Plugs(Weight::Regular).into(),
                membership_status_look(readings, clock),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, input);
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, input.reading, clock))
                        .value(value_view(config, input.reading, clock, &gestures))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(
                row![
                    icon_view(config, input.reading, clock),
                    value_view(config, input.reading, clock, &gestures)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading, clock, &gestures),
        }
    }

    fn update(
        &mut self,
        message: TailnetRowMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<TailnetRowMessage> {
        match message {
            TailnetRowMessage::Press(_) => NodeAction::None,
            TailnetRowMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for TailscaleMembership {
    type CardInput<'input> = PlacedReading<'input, TailnetReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            readings
                .tailscale
                .sections_described_by(|tailscale| tailscale_hover_card(tailscale, clock))
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
