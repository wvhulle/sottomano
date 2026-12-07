use corredo::engagement::Engagement;
use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;

use crate::group_indicators::node_tree::CardedNode;
mod calendar_date;
pub(crate) mod time_of_day;
mod zone_clock;
mod zone_clocks;

use std::time::Duration;

use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use self::{
    calendar_date::{CalendarDate, CalendarDateMessage, LocalDate},
    time_of_day::{LocalTime, TimeOfDay, TimeOfDayMessage, local_time_pinning},
    zone_clocks::{ZoneClocks, ZoneClocksMessage},
};
use crate::group_indicators::{
    node_tree::{
        GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage, PanelItem, PanelNode,
        PinState,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub const TICK: Duration = Duration::from_secs(1);

pub struct ClockGroup {
    pub time_of_day: TimeOfDay,
    pub calendar_date: CalendarDate,
    pub zone_clocks: ZoneClocks,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ClockMessage {
    TimeOfDay(TimeOfDayMessage),
    CalendarDate(CalendarDateMessage),
    ZoneClocks(ZoneClocksMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ClockMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClockMessage::State(message)
    }
}

impl ClockGroup {
    #[must_use]
    pub fn new(config: &Config) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Clock));
        Self {
            time_of_day: TimeOfDay {
                time: SubscribedSnapshot::default(),
                state: IndicatorState {
                    pinning: local_time_pinning(config),
                    ..IndicatorState::from(state.row_key(NodeName::fixed(LocalTime::NAME)))
                },
            },
            calendar_date: CalendarDate {
                date: SubscribedSnapshot::default(),
                state: IndicatorState::from(state.row_key(NodeName::fixed(LocalDate::NAME))),
            },
            zone_clocks: ZoneClocks::new(state.identity.clone(), config),
            state,
        }
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, ClockMessage> {
        self.time_of_day
            .view(config, clock, place)
            .map(ClockMessage::TimeOfDay)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClockMessage>> {
        let place = NodePlace::MenuRow(layout);
        [
            self.time_of_day.state.menu_item(
                self.time_of_day
                    .view(config, clock, place)
                    .map(ClockMessage::TimeOfDay),
            ),
            self.calendar_date.state.menu_item(
                self.calendar_date
                    .view(config, clock, place)
                    .map(ClockMessage::CalendarDate),
            ),
        ]
        .into_iter()
        .chain(
            self.zone_clocks
                .rows_view(config, clock, layout)
                .into_iter()
                .map(|row| row.map(ClockMessage::ZoneClocks)),
        )
        .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClockMessage> {
        NodeAction::Batch(
            [
                self.time_of_day
                    .update(TimeOfDayMessage::State(message.clone()), config, clock)
                    .map(ClockMessage::TimeOfDay),
                self.calendar_date
                    .update(CalendarDateMessage::State(message.clone()), config, clock)
                    .map(ClockMessage::CalendarDate),
            ]
            .into_iter()
            .chain([self
                .zone_clocks
                .update(ZoneClocksMessage::State(message.clone()), config, clock)
                .map(ClockMessage::ZoneClocks)])
            .collect(),
        )
    }
}

impl PanelNode for ClockGroup {
    type Message = ClockMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, ClockMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ClockMessage> {
            IconGlyph::from(Phosphor::Watch(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        NodePlace::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::Handle(_) => {
                row![icon_view(config), self.headline_view(config, clock, place)]
                    .spacing(config.theme.spacing.item_gap)
                    .align_y(Alignment::Center)
                    .into()
            }
            NodePlace::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(icon_view(config))
                        .value(self.headline_view(config, clock, place))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.time_of_day.state.effective_pin() == PinState::Pinned).then(|| {
                            self.time_of_day
                                .view(config, clock, NodePlace::PanelItem)
                                .map(ClockMessage::TimeOfDay)
                        }),
                        (self.calendar_date.state.effective_pin() == PinState::Pinned).then(|| {
                            self.calendar_date
                                .view(config, clock, NodePlace::PanelItem)
                                .map(ClockMessage::CalendarDate)
                        }),
                        Some(
                            self.zone_clocks
                                .view(config, clock, NodePlace::PanelItem)
                                .map(ClockMessage::ZoneClocks),
                        ),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: ClockMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClockMessage> {
        match message {
            ClockMessage::TimeOfDay(message) => self
                .time_of_day
                .update(message, config, clock)
                .map(ClockMessage::TimeOfDay),
            ClockMessage::CalendarDate(message) => self
                .calendar_date
                .update(message, config, clock)
                .map(ClockMessage::CalendarDate),
            ClockMessage::ZoneClocks(message) => self
                .zone_clocks
                .update(message, config, clock)
                .map(ClockMessage::ZoneClocks),
            ClockMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ClockMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<ClockMessage> {
        Subscription::batch(
            [
                self.time_of_day
                    .subscription(config)
                    .map(ClockMessage::TimeOfDay),
                self.calendar_date
                    .subscription(config)
                    .map(ClockMessage::CalendarDate),
            ]
            .into_iter()
            .chain([self
                .zone_clocks
                .subscription(config)
                .map(ClockMessage::ZoneClocks)]),
        )
    }
}

impl ClockGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Clock.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.time_of_day.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.time_of_day.name() => Some(self.time_of_day.hover_card(
                config,
                clock,
                NodePlace::PanelItem,
            )),
            name if *name == self.calendar_date.name() => Some(self.calendar_date.hover_card(
                config,
                clock,
                NodePlace::PanelItem,
            )),
            name => match self
                .zone_clocks
                .clocks
                .iter()
                .find(|zone_clock| zone_clock.name() == *name)
            {
                Some(zone_clock) => {
                    Some(zone_clock.hover_card(config, clock, NodePlace::PanelItem))
                }
                None => None,
            },
        }
    }
}
