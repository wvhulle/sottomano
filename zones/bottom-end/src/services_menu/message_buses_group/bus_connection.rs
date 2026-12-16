use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Alignment, Element, widget::row};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState,
        NodeAction, NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionBody, dictionary_table, shown_hover_card::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    ShellSource,
    system_protocol_clients::{
        bus_connection_lifecycle::{BusConnectionLoss, MessageBus},
        dbus_desktop_buses::{SessionBus, SystemBus},
    },
};
use sottomano_toml_config::{Config, severity::Severity};

#[derive(Debug, Clone, Copy)]
pub enum BusConnectionReading<'parent> {
    Connecting,
    Connected { unique_name: &'parent str },
    ConnectionLost(&'parent BusConnectionLoss),
}

impl<'parent> From<&'parent BusLink<SessionBus>> for BusConnectionReading<'parent> {
    fn from(link: &'parent BusLink<SessionBus>) -> Self {
        match link {
            BusLink::Connecting => BusConnectionReading::Connecting,
            BusLink::Connected(session_bus) => BusConnectionReading::Connected {
                unique_name: session_bus
                    .connection
                    .unique_name()
                    .expect("a message bus assigns every connection a unique name")
                    .as_str(),
            },
            BusLink::ConnectionLost(loss) => BusConnectionReading::ConnectionLost(loss),
        }
    }
}

impl<'parent> From<&'parent BusLink<SystemBus>> for BusConnectionReading<'parent> {
    fn from(link: &'parent BusLink<SystemBus>) -> Self {
        match link {
            BusLink::Connecting => BusConnectionReading::Connecting,
            BusLink::Connected(system_bus) => BusConnectionReading::Connected {
                unique_name: system_bus
                    .connection
                    .unique_name()
                    .expect("a message bus assigns every connection a unique name")
                    .as_str(),
            },
            BusLink::ConnectionLost(loss) => BusConnectionReading::ConnectionLost(loss),
        }
    }
}

impl BusConnectionReading<'_> {
    const fn description(self) -> &'static str {
        match self {
            BusConnectionReading::Connecting => "connecting",
            BusConnectionReading::Connected { .. } => "connected",
            BusConnectionReading::ConnectionLost(_) => "connection lost",
        }
    }

    const fn status_look(self) -> StatusLook {
        match self {
            BusConnectionReading::Connecting => StatusLook {
                activity: Activity::Pending,
                severity: Severity::Normal,
            },
            BusConnectionReading::Connected { .. } => StatusLook {
                activity: Activity::On,
                severity: Severity::Normal,
            },
            BusConnectionReading::ConnectionLost(_) => StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
        }
    }
}

impl ShellSource for BusConnectionReading<'_> {}

fn connection_body(
    reading: &BusConnectionReading<'_>,
    _config: &Config,
    _clock: Clock,
) -> SectionBody {
    let details = match *reading {
        BusConnectionReading::Connecting => vec![LabeledValue::new("State", "connecting")],
        BusConnectionReading::Connected { unique_name } => vec![
            LabeledValue::new("State", "connected"),
            LabeledValue::new("Unique name", unique_name.to_owned()),
        ],
        BusConnectionReading::ConnectionLost(loss) => vec![
            LabeledValue::new("State", "connection lost"),
            LabeledValue::new("Cause", loss.to_string()),
        ],
    };
    SectionBody::from(dictionary_table(details))
}

pub struct BusConnection {
    pub bus: MessageBus,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum BusConnectionMessage {
    Reconnect,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for BusConnectionMessage {
    fn from(message: NodeStateMessage) -> Self {
        BusConnectionMessage::State(message)
    }
}

impl BusConnection {
    pub fn indicator_name(bus: MessageBus) -> &'static str {
        match bus {
            MessageBus::Session => "Session bus",
            MessageBus::System => "System bus",
        }
    }
}

impl PanelNode for BusConnection {
    type Message = BusConnectionMessage;
    type FromParent<'parent> = BusConnectionReading<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, BusConnectionMessage> {
        NodeGestures {
            gestures: match from_parent {
                BusConnectionReading::ConnectionLost(_) => vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "connect to the bus again".into(),
                    response: GestureResponse::Sends(BusConnectionMessage::Reconnect),
                }],
                BusConnectionReading::Connecting | BusConnectionReading::Connected { .. } => {
                    Vec::new()
                }
            },
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BusConnectionMessage> {
        let icon_view = move || -> Element<'node, BusConnectionMessage> {
            status_glyph(
                Phosphor::PlugsConnected(Weight::Regular).into(),
                from_parent.status_look(),
                config.theme.font.icon_size_px,
            )
        };
        let value_view = move || -> Element<'node, BusConnectionMessage> {
            panel_text(&config.theme.font, from_parent.description()).into()
        };
        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| icon_view())
                        .value(value_view())
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![icon_view(), value_view()]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(),
        }
    }

    fn update(
        &mut self,
        message: BusConnectionMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BusConnectionMessage> {
        match message {
            BusConnectionMessage::Reconnect => {
                NodeAction::Shell(ShellRequest::ReconnectBus(self.bus))
            }
            BusConnectionMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for BusConnection {
    fn name(&self) -> NodeName {
        NodeName::fixed(BusConnection::indicator_name(self.bus))
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent)
            .hover_card([Section::shell(
                "Connection",
                &from_parent,
                config,
                clock,
                connection_body,
            )])
    }
}
