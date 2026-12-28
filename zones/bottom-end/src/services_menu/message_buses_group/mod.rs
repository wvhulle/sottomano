use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::message_bus_indicators::MessageBusKey,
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
    pub indicators: ChildNodes<MessageBusesGroup>,
    pub state: GroupState,
}

impl Default for MessageBusesGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::MessageBuses));
        Self {
            readings: MessageBusReadings {
                session_bus: BusLink::Connecting,
                system_bus: BusLink::Connecting,
                session_daemon_warnings: LatestSourceValue::default(),
                system_daemon_warnings: LatestSourceValue::default(),
            },
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    MessageBusKey::SessionBus,
                    BusConnection::from(MessageBus::Session),
                )
                .quiet(
                    &state,
                    MessageBusKey::SystemBus,
                    BusConnection::from(MessageBus::System),
                )
                .quiet(
                    &state,
                    MessageBusKey::DaemonWarnings,
                    BusDaemonWarnings::default(),
                ),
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
        &self.indicators[key]
    }
}

impl PanelNode for MessageBusesGroup {
    type ChildKey = MessageBusKey;
    type Child = dyn IndicatorNode<MessageBusesGroup>;
    type ChildMessage = BusReconnectMessage;
    type ChildInput<'parent> = &'parent MessageBusReadings;
    type Message = MessageBusesMessage;

    fn child_keys(&self) -> impl Iterator<Item = MessageBusKey> {
        self.indicators.entries.keys().copied()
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

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, MessageBusesMessage>> {
        self.indicators
            .menu_rows(&self.readings, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, MessageBusesMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::PlugsConnected(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Shown(
                    panel_text(&config.theme.font, self.headline_text()).into(),
                ),
                gestures: NodeGestures::default(),
            },
            &self.readings,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::fixed(MessageBusKey::SessionBus.title());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            &self.readings,
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: MessageBusesMessage,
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
            MessageBusesMessage::Indicator(KeyedChildEvent { key, event }) => self
                .indicators
                .update(key, event, &self.readings, &self.state, config, clock),
            MessageBusesMessage::State(message) => {
                self.readings.session_bus.adopt(&message);
                self.readings.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self) -> Subscription<MessageBusesMessage> {
        match self
            .indicators
            .liveness_among([MessageBusKey::DaemonWarnings], &self.state)
        {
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
