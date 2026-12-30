use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, KeyedGroupMessage, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::message_bus_indicators::MessageBusKey,
    menu_handles::menu_group_keys::ServicesGroupKey,
    shell_theme::themed_text::panel_text,
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::{
        bus_connection_lifecycle::{BusDaemonUnit, MessageBus},
        dbus_desktop_buses::{SessionBus, SystemBus},
    },
    systemd_units_journal::{
        SystemdUnitScope,
        journal_bus_daemon_warnings::{
            BusDaemonJournal, BusDaemonWarning, BusDaemonWarningsSource,
        },
    },
};
use sottomano_toml_config::Config;

use self::{
    bus_connection::{BusConnection, BusConnectionReading},
    bus_daemon_warnings::BusDaemonWarnings,
};
use crate::services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage};

mod bus_connection;
mod bus_daemon_warnings;

type DaemonWarningsDelivery =
    Result<Vec<BusDaemonWarning>, <BusDaemonWarningsSource as Source>::SourceError>;

#[derive(Debug, Clone)]
pub enum BusReconnectMessage {
    Reconnect,
}

#[derive(Debug, Clone)]
pub enum MessageBusesMessage {
    SessionDaemonWarnings(DaemonWarningsDelivery),
    SystemDaemonWarnings(DaemonWarningsDelivery),
    Indicator(KeyedChildEvent<MessageBusKey, BusReconnectMessage>),
    State(NodeStateMessage),
}

pub struct MessageBusReadings {
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub session_daemon_warnings: LatestSourceValue<BusDaemonWarningsSource>,
    pub system_daemon_warnings: LatestSourceValue<BusDaemonWarningsSource>,
}

impl MessageBusReadings {
    fn connection(&self, bus: MessageBus) -> BusConnectionReading<'_> {
        match bus {
            MessageBus::Session => BusConnectionReading::from(&self.session_bus),
            MessageBus::System => BusConnectionReading::from(&self.system_bus),
        }
    }
}

pub struct MessageBusesGroup {
    pub readings: MessageBusReadings,
    pub indicators: BTreeMap<MessageBusKey, Box<dyn IndicatorNode<MessageBusesGroup>>>,
    pub state: GroupState,
}

impl Default for MessageBusesGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            readings: MessageBusReadings {
                session_bus: BusLink::Connecting,
                system_bus: BusLink::Connecting,
                session_daemon_warnings: LatestSourceValue::default(),
                system_daemon_warnings: LatestSourceValue::default(),
            },
            indicators: {
                let indicators: [(MessageBusKey, Box<dyn IndicatorNode<MessageBusesGroup>>); 3] = [
                    (
                        MessageBusKey::SessionBus,
                        Box::new(BusConnection::from(MessageBus::Session)),
                    ),
                    (
                        MessageBusKey::SystemBus,
                        Box::new(BusConnection::from(MessageBus::System)),
                    ),
                    (
                        MessageBusKey::DaemonWarnings,
                        Box::new(BusDaemonWarnings::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl From<KeyedChildEvent<MessageBusKey, BusReconnectMessage>> for MessageBusesMessage {
    fn from(event: KeyedChildEvent<MessageBusKey, BusReconnectMessage>) -> Self {
        MessageBusesMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for MessageBusesMessage {
    fn from(message: NodeStateMessage) -> Self {
        MessageBusesMessage::State(message)
    }
}

impl Index<MessageBusKey> for MessageBusesGroup {
    type Output = dyn IndicatorNode<MessageBusesGroup>;

    fn index(&self, key: MessageBusKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for MessageBusesGroup {
    type ChildKey = MessageBusKey;
    type Child = dyn IndicatorNode<MessageBusesGroup>;
    type ChildMessage = BusReconnectMessage;
    type ChildInput<'parent> = &'parent MessageBusReadings;
    type Message = MessageBusesMessage;

    fn child_keys(&self) -> impl Iterator<Item = MessageBusKey> {
        self.indicators.keys().copied()
    }
}

impl Display for MessageBusesGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::MessageBuses.title())
    }
}

fn daemon_warnings_subscription(
    daemon_unit: BusDaemonUnit,
    unit_scope: SystemdUnitScope,
) -> Subscription<DaemonWarningsDelivery> {
    match daemon_unit {
        BusDaemonUnit::Systemd(daemon_unit) => source_subscription(BusDaemonWarningsSource {
            daemon_journal: BusDaemonJournal {
                daemon_unit,
                unit_scope,
            },
        }),
        BusDaemonUnit::Unmanaged => Subscription::none(),
    }
}

impl MessageBusesGroup {
    fn headline_text(&self) -> &'static str {
        match (
            BusConnectionReading::from(&self.readings.session_bus),
            BusConnectionReading::from(&self.readings.system_bus),
        ) {
            (BusConnectionReading::ConnectionLost(_), _)
            | (_, BusConnectionReading::ConnectionLost(_)) => "connection lost",
            (BusConnectionReading::Connecting, _) | (_, BusConnectionReading::Connecting) => {
                "connecting"
            }
            (BusConnectionReading::Connected { .. }, BusConnectionReading::Connected { .. }) => {
                "connected"
            }
        }
    }
}

impl GroupNode for MessageBusesGroup {
    type Parent = ServicesMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input(&self, (): ()) -> &MessageBusReadings {
        &self.readings
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::PlugsConnected(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(
                panel_text(&config.theme.font, self.headline_text()).into(),
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: (),
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[MessageBusKey::SessionBus].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &ServicesGroupKey,
        message: MessageBusesMessage,
        _input: (),
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MessageBusesMessage> {
        match message {
            MessageBusesMessage::SessionDaemonWarnings(delivery) => {
                self.readings
                    .session_daemon_warnings
                    .receive(delivery, clock);
                NodeAction::None
            }
            MessageBusesMessage::SystemDaemonWarnings(delivery) => {
                self.readings
                    .system_daemon_warnings
                    .receive(delivery, clock);
                NodeAction::None
            }
            MessageBusesMessage::Indicator(KeyedChildEvent { key, event }) => {
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    &self.readings,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            MessageBusesMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: (), _config: &Config) -> Subscription<MessageBusesMessage> {
        match self.liveness_among([MessageBusKey::DaemonWarnings], &self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => Subscription::batch([
                self.readings.session_bus.subscription(|session_bus| {
                    daemon_warnings_subscription(
                        session_bus.daemon_unit,
                        SystemdUnitScope::UserSession,
                    )
                    .map(MessageBusesMessage::SessionDaemonWarnings)
                }),
                self.readings.system_bus.subscription(|system_bus| {
                    daemon_warnings_subscription(
                        system_bus.daemon_unit,
                        SystemdUnitScope::SystemWide,
                    )
                    .map(MessageBusesMessage::SystemDaemonWarnings)
                }),
            ]),
        }
    }
}

impl From<KeyedGroupMessage<ServicesGroupKey, MessageBusesMessage>> for ServicesMenuMessage {
    fn from(keyed: KeyedGroupMessage<ServicesGroupKey, MessageBusesMessage>) -> Self {
        ServicesMenuMessage::MessageBuses(keyed.message)
    }
}

impl TryFrom<ServicesMenuMessage> for MessageBusesMessage {
    type Error = ServicesMenuMessage;

    fn try_from(message: ServicesMenuMessage) -> Result<Self, ServicesMenuMessage> {
        match message {
            ServicesMenuMessage::MessageBuses(message) => Ok(message),
            other => Err(other),
        }
    }
}
