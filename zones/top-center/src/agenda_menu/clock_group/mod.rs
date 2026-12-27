use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use chrono_tz::Tz;
use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEntry, ChildNodes, DrawPlacement, GroupHeadline, GroupState, KeyedChildEvent,
    NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::clock_indicators::ClockIndicatorKey,
};
use sottomano_system_readings::Source;
use sottomano_toml_config::Config;

use self::{
    calendar_date::{CalendarDate, LocalDate, LocalDateSource},
    time_of_day::{LocalTime, LocalTimeSource, TimeOfDay, local_time_pinning},
    zone_clock::{ZoneClock, ZoneTime, ZoneTimeSource, city_name},
};

mod calendar_date;
pub mod time_of_day;
mod zone_clock;

pub const TICK: Duration = Duration::from_secs(1);

pub struct ClockGroup {
    pub indicators: ChildNodes<ClockGroup>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ClockIndicatorMessage {
    Time(Result<LocalTime, <LocalTimeSource as Source>::SourceError>),
    Date(Result<LocalDate, <LocalDateSource as Source>::SourceError>),
    ZoneTime(Result<ZoneTime, <ZoneTimeSource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum ClockMessage {
    Indicator(KeyedChildEvent<ClockIndicatorKey, ClockIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<ClockIndicatorKey, ClockIndicatorMessage>> for ClockMessage {
    fn from(event: KeyedChildEvent<ClockIndicatorKey, ClockIndicatorMessage>) -> Self {
        ClockMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ClockMessage {
    fn from(message: NodeStateMessage) -> Self {
        ClockMessage::State(message)
    }
}

impl Index<ClockIndicatorKey> for ClockGroup {
    type Output = ChildEntry<ClockGroup>;

    fn index(&self, key: ClockIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for ClockGroup {
    type ChildKey = ClockIndicatorKey;
    type Child = ChildEntry<ClockGroup>;
    type ChildMessage = ClockIndicatorMessage;
    type ChildInput<'parent> = ();
    type Message = ClockMessage;

    fn child_keys(&self) -> impl Iterator<Item = ClockIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for ClockGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Clock.title())
    }
}

fn zone_clock_keys(zones: &[Tz]) -> impl Iterator<Item = ClockIndicatorKey> {
    zones
        .iter()
        .enumerate()
        .map(|(listed_position, zone)| ClockIndicatorKey::ZoneClock {
            listed_position,
            city: city_name(*zone),
        })
}

impl ClockGroup {
    #[must_use]
    pub fn new(config: &Config) -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Clock));
        let mut clock_group = Self {
            indicators: ChildNodes::default()
                .quiet(&state, ClockIndicatorKey::LocalTime, TimeOfDay::default())
                .quiet(
                    &state,
                    ClockIndicatorKey::LocalDate,
                    CalendarDate::default(),
                ),
            state,
        };
        clock_group.follow_config(config);
        clock_group
    }

    fn follow_config(&mut self, config: &Config) {
        self.indicators[ClockIndicatorKey::LocalTime]
            .state
            .indicator_mut()
            .pinning = local_time_pinning(config);
        let zones = &config.calendar.other_time_zones;
        self.indicators.entries.retain(|key, _entry| match key {
            ClockIndicatorKey::ZoneClock { .. } => {
                zone_clock_keys(zones).any(|configured| configured == *key)
            }
            ClockIndicatorKey::LocalTime | ClockIndicatorKey::LocalDate => true,
        });
        zone_clock_keys(zones).zip(zones).for_each(|(key, zone)| {
            if !self.indicators.entries.contains_key(&key) {
                self.indicators
                    .renew_quiet(&self.state, key, ZoneClock::from(*zone));
            }
        });
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ClockMessage>> {
        self.indicators
            .menu_rows((), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ClockMessage> {
        let icon = IconGlyph::from(Phosphor::Watch(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self
                    .indicators
                    .value(ClockIndicatorKey::LocalTime, (), config, clock),
                gestures: NodeGestures::default(),
            },
            (),
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::Named(ClockIndicatorKey::LocalTime.to_string().into());
        self.indicators
            .named_card(self.state.headline_row(row, &headline), (), config, clock)
    }

    pub fn update(
        &mut self,
        message: ClockMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClockMessage> {
        self.follow_config(config);
        match message {
            ClockMessage::Indicator(KeyedChildEvent { key, event }) => {
                self.indicators
                    .update(key, event, (), &self.state, config, clock)
            }
            ClockMessage::State(message) => self.indicators.state_changed(message, &mut self.state),
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<ClockMessage> {
        self.indicators.subscription((), &self.state, config)
    }
}
