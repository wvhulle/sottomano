use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::message_bus_indicators::MessageBusKey,
    shell_theme::{
        engaged_looks::status_glyph,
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

use super::{BusReconnectMessage, MessageBusReadings, MessageBusesGroup};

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
    pub const fn description(self) -> &'static str {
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

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusConnectionSection {
    Connection,
}

pub struct BusConnection {
    pub state: ChildState,
    pub bus: MessageBus,
    pub sections: BTreeMap<BusConnectionSection, SectionNode<BusConnection>>,
    pub press_states: PressStates<BusConnection, ()>,
}

impl From<MessageBus> for BusConnection {
    fn from(bus: MessageBus) -> Self {
        Self {
            state: ChildState::default(),
            bus,
            sections: BTreeMap::from([(
                BusConnectionSection::Connection,
                SectionNode::<BusConnection>::listed("Connection", |node, input, config, clock| {
                    Section::shell(
                        "Connection",
                        &input.connection(node.bus),
                        config,
                        clock,
                        connection_body,
                    )
                }),
            )]),
            press_states: PressStates {
                current: |node, input| match input.connection(node.bus) {
                    BusConnectionReading::ConnectionLost(_) => PressOffer::Offered(()),
                    BusConnectionReading::Connecting | BusConnectionReading::Connected { .. } => {
                        PressOffer::Unoffered
                    }
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: "connect to the bus again",
                        respond: |_node, (), _input, _config| {
                            GestureResponse::Sends(BusReconnectMessage::Reconnect)
                        },
                    }],
                )]),
            },
        }
    }
}

impl Display for BusConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.bus {
            MessageBus::Session => MessageBusKey::SessionBus,
            MessageBus::System => MessageBusKey::SystemBus,
        }
        .fmt(formatter)
    }
}

impl Index<BusConnectionSection> for BusConnection {
    type Output = SectionNode<BusConnection>;

    fn index(&self, section: BusConnectionSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BusConnection {
    type ChildKey = BusConnectionSection;
    type Child = SectionNode<BusConnection>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent MessageBusReadings;
    type Message = BusReconnectMessage;

    fn child_keys(&self) -> impl Iterator<Item = BusConnectionSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<MessageBusesGroup> for BusConnection {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::PlugsConnected(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: &'node MessageBusReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, BusReconnectMessage> {
        status_glyph(
            self.node_glyph(),
            input.connection(self.bus).status_look(),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: &'node MessageBusReadings,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, BusReconnectMessage> {
        ControlledValue::Uncontrolled(
            panel_text(&config.theme.font, input.connection(self.bus).description()).into(),
        )
    }

    fn gestures<'node>(
        &'node self,
        input: &'node MessageBusReadings,
        config: &'node Config,
    ) -> NodeGestures<'node, BusReconnectMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn update(
        &mut self,
        message: BusReconnectMessage,
        _input: &MessageBusReadings,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<BusReconnectMessage>> {
        match message {
            BusReconnectMessage::Reconnect => {
                NodeAction::Shell(ShellRequest::ReconnectBus(self.bus))
            }
        }
    }
}
