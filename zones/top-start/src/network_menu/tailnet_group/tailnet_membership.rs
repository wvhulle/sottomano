use bytesize::ByteSize;
use chrono::TimeDelta;
use corredo::popovers::{ControlledValue, MenuRow, MenuRowContent};
use iced::{Alignment, Element, alignment::Horizontal, widget::row};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState, NodeAction,
        NodeGesture, NodeGestures, NodeValue, PanelItem, PanelNode,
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
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, headed_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_key::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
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

use super::tailnet_presses::{TailnetPress, TailnetRowMessage};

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

pub struct TailscaleMembership {
    pub state: IndicatorState,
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

impl TailscaleMembership {
    pub const NAME: &str = TailscaleSource::NAME;
}

impl PanelNode for TailscaleMembership {
    type Message = TailnetRowMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<TailscaleSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, TailnetRowMessage> {
        let tailscale = from_parent;
        let switch = tailscale.get().map(|tailscale| match tailscale.switch() {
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
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TailnetRowMessage> {
        fn value_view<'node>(
            config: &'node Config,
            tailscale: &'node LatestSourceValue<TailscaleSource>,
            gestures: &NodeGestures<'node, TailnetRowMessage>,
        ) -> ControlledValue<'node, TailnetRowMessage> {
            NodeValue::from(tailscale).controlled_view(config, |tailscale_status| {
                let switch = gestures.power_glyph().view(config);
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

        fn icon_view<'node>(
            config: &Config,
            tailscale: &LatestSourceValue<TailscaleSource>,
            clock: Clock,
        ) -> Element<'node, TailnetRowMessage> {
            status_glyph(
                Phosphor::Plugs(Weight::Regular).into(),
                membership_status_look(tailscale, clock),
                config.theme.font.icon_size_px,
            )
        }

        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view(config, from_parent, clock))
                        .controlled_value(value_view(config, from_parent, &gestures))
                        .toggles(self.state.toggles(config)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    icon_view(config, from_parent, clock),
                    value_view(config, from_parent, &gestures)
                        .joined(config.theme.spacing.item_gap)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => {
                value_view(config, from_parent, &gestures).joined(config.theme.spacing.item_gap)
            }
        }
    }

    fn update(
        &mut self,
        message: TailnetRowMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TailnetRowMessage> {
        match message {
            TailnetRowMessage::Press(_) => NodeAction::None,
            TailnetRowMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for TailscaleMembership {
    fn name(&self) -> NodeName {
        NodeName::fixed(Self::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let tailscale = from_parent;
        let sections = [
            tailscale.section(|tailscale| tailscale_section(tailscale, clock)),
            tailscale.titled_section("Online peers", |tailscale_value| {
                online_peers_section(&OnlinePeers::from(tailscale_value))
            }),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
