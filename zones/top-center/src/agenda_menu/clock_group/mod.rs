use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    time::Duration,
};

use chrono_tz::Tz;
use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode, KeyedChildEvent,
    KeyedGroupMessage, ListedIndicator, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::clock_indicators::ClockIndicatorKey,
    menu_handles::menu_group_keys::AgendaGroupKey,
};
use sottomano_system_readings::Source;
use sottomano_toml_config::Config;

use self::{
    calendar_date::{CalendarDate, LocalDate, LocalDateSource},
    time_of_day::{LocalTime, LocalTimeSource, TimeOfDay, local_time_pinning},
    zone_clock::{ZoneClock, ZoneTime, ZoneTimeSource, city_name},
};
use crate::agenda_menu::{AgendaInput, AgendaMenu, menu_routing::AgendaMenuMessage};

mod calendar_date;
pub mod time_of_day;
mod zone_clock;

pub const TICK: Duration = Duration::from_secs(1);

pub struct ClockGroup {
    pub indicators: BTreeMap<ClockIndicatorKey, Box<dyn IndicatorNode<ClockGroup>>>,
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
    type Output = dyn IndicatorNode<ClockGroup>;

    fn index(&self, key: ClockIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ClockGroup {
    type ChildKey = ClockIndicatorKey;
    type Child = dyn IndicatorNode<ClockGroup>;
    type ChildMessage = ClockIndicatorMessage;
    type ChildInput<'parent> = ();
    type Message = ClockMessage;

    fn child_keys(&self) -> impl Iterator<Item = ClockIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for ClockGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Clock.title())
    }
}

fn zone_clock_keys(zones: &[Tz]) -> impl Iterator<Item = ClockIndicatorKey> {
    zones.iter().map(|zone| ClockIndicatorKey::ZoneClock {
        city: city_name(*zone),
    })
}

impl ClockGroup {
    #[must_use]
    pub fn new(group_key: &AgendaGroupKey, config: &Config) -> Self {
        let state = GroupState::default();
        let mut clock_group = Self {
            indicators: {
                let indicators: [(ClockIndicatorKey, Box<dyn IndicatorNode<ClockGroup>>); 2] = [
                    (ClockIndicatorKey::LocalTime, Box::new(TimeOfDay::default())),
                    (
                        ClockIndicatorKey::LocalDate,
                        Box::new(CalendarDate::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        };
        clock_group.follow_config(*group_key, config);
        clock_group
    }

    fn follow_config(&mut self, group_key: AgendaGroupKey, config: &Config) {
        if let Some(local_time) = self.indicators.get_mut(&ClockIndicatorKey::LocalTime) {
            local_time.state_mut().indicator_mut().pinning = local_time_pinning(config);
        }
        let zones = &config.calendar.other_time_zones;
        self.indicators.retain(|key, _indicator| match key {
            ClockIndicatorKey::ZoneClock { .. } => {
                zone_clock_keys(zones).any(|configured| configured == *key)
            }
            ClockIndicatorKey::LocalTime | ClockIndicatorKey::LocalDate => true,
        });
        zone_clock_keys(zones).zip(zones).for_each(|(key, zone)| {
            if !self.indicators.contains_key(&key) {
                Self::renew_indicator(
                    &mut self.indicators,
                    (key, Box::new(ZoneClock::from(*zone))),
                    &group_key,
                    &self.state,
                );
            }
        });
    }
}

impl GroupNode for ClockGroup {
    type Parent = AgendaMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![ListedIndicator::discovered(
            ZoneClock::discovered_glyph(),
            "Each other time zone",
            ZoneClock::listed_sections(),
        )]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: AgendaInput<'node>) {}

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Watch(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        _input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let icon = self
            .node_glyph()
            .view(config.theme.font.icon_size_px, text_color);
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: self[ClockIndicatorKey::LocalTime].headline_value(
                ClockIndicatorKey::LocalTime,
                (),
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        _input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[ClockIndicatorKey::LocalTime].hover_card((), config, clock)
    }

    fn update(
        &mut self,
        group_key: &AgendaGroupKey,
        message: ClockMessage,
        _input: AgendaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ClockMessage> {
        self.follow_config(*group_key, config);
        match message {
            ClockMessage::Indicator(KeyedChildEvent { key, event }) => Self::update_indicator(
                &mut self.indicators,
                KeyedChildEvent { key, event },
                (),
                group_key,
                &self.state,
                config,
                clock,
            ),
            ClockMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(&self, _input: AgendaInput<'_>, config: &Config) -> Subscription<ClockMessage> {
        self.indicator_subscriptions((), &self.state, config)
    }
}

impl From<KeyedGroupMessage<AgendaGroupKey, ClockMessage>> for AgendaMenuMessage {
    fn from(keyed: KeyedGroupMessage<AgendaGroupKey, ClockMessage>) -> Self {
        AgendaMenuMessage::Clock(keyed.message)
    }
}

impl TryFrom<AgendaMenuMessage> for ClockMessage {
    type Error = AgendaMenuMessage;

    fn try_from(message: AgendaMenuMessage) -> Result<Self, AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::Clock(message) => Ok(message),
            other => Err(other),
        }
    }
}
