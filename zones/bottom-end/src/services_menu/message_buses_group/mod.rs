mod bus_connection;

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
    PanelItem, PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::system_protocol_clients::{
    bus_connection_lifecycle::MessageBus,
    dbus_desktop_buses::{SessionBus, SystemBus},
};
use sottomano_toml_config::Config;

use self::bus_connection::{BusConnection, BusConnectionMessage, BusConnectionReading};
use crate::services_menu::row_shown;

pub struct MessageBusesGroup {
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
    pub session_connection: BusConnection,
    pub system_connection: BusConnection,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum MessageBusesMessage {
    SessionConnection(BusConnectionMessage),
    SystemConnection(BusConnectionMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for MessageBusesMessage {
    fn from(message: NodeStateMessage) -> Self {
        MessageBusesMessage::State(message)
    }
}

impl Default for MessageBusesGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(
            IndicatorGroupFamily::MessageBuses,
        ));
        let connection = |bus| BusConnection {
            bus,
            state: IndicatorState::from(
                state.row_key(&NodeName::fixed(BusConnection::indicator_name(bus))),
            ),
        };
        Self {
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            session_connection: connection(MessageBus::Session),
            system_connection: connection(MessageBus::System),
            state,
        }
    }
}

impl MessageBusesGroup {
    fn headline_text(&self) -> &'static str {
        match (
            BusConnectionReading::from(&self.session_bus),
            BusConnectionReading::from(&self.system_bus),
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
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        placed: impl Fn(&IndicatorState, Element<'node, MessageBusesMessage>) -> Placed,
    ) -> Vec<Placed> {
        [
            row_shown(
                place,
                Presence::Listed,
                self.session_connection.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.session_connection.state,
                    self.session_connection
                        .view(
                            config,
                            clock,
                            place,
                            BusConnectionReading::from(&self.session_bus),
                            &self.state,
                        )
                        .map(MessageBusesMessage::SessionConnection),
                )
            }),
            row_shown(
                place,
                Presence::Listed,
                self.system_connection.state.effective_pin(&self.state),
            )
            .then(|| {
                placed(
                    &self.system_connection.state,
                    self.system_connection
                        .view(
                            config,
                            clock,
                            place,
                            BusConnectionReading::from(&self.system_bus),
                            &self.state,
                        )
                        .map(MessageBusesMessage::SystemConnection),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<MessageBusesMessage> {
        NodeAction::Batch(vec![
            self.session_connection
                .update(
                    BusConnectionMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MessageBusesMessage::SessionConnection),
            self.system_connection
                .update(
                    BusConnectionMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(MessageBusesMessage::SystemConnection),
        ])
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::MessageBuses.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.session_connection.name();
        match self.state.headline_row(row, &headline_name) {
            name if *name == self.session_connection.name() => {
                Some(self.session_connection.hover_card(
                    config,
                    clock,
                    BusConnectionReading::from(&self.session_bus),
                    &self.state,
                ))
            }
            name if *name == self.system_connection.name() => {
                Some(self.system_connection.hover_card(
                    config,
                    clock,
                    BusConnectionReading::from(&self.system_bus),
                    &self.state,
                ))
            }
            _ => None,
        }
    }
}

impl PanelNode for MessageBusesGroup {
    type Message = MessageBusesMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, MessageBusesMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, MessageBusesMessage> {
            IconGlyph::from(Phosphor::PlugsConnected(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(panel_text(&config.theme.font, self.headline_text()))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                icon_view(config),
                panel_text(&config.theme.font, self.headline_text())
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: MessageBusesMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<MessageBusesMessage> {
        match message {
            MessageBusesMessage::SessionConnection(message) => self
                .session_connection
                .update(message, config, clock, &self.state)
                .map(MessageBusesMessage::SessionConnection),
            MessageBusesMessage::SystemConnection(message) => self
                .system_connection
                .update(message, config, clock, &self.state)
                .map(MessageBusesMessage::SystemConnection),
            MessageBusesMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                self.session_bus.adopt(&message);
                self.system_bus.adopt(&message);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            MessageBusesMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<MessageBusesMessage> {
        Subscription::none()
    }
}
