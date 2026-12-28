use std::{
    cmp::Ordering,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    future::{Future, ready},
    ops::Index,
    time::Duration,
};

use chrono::{DateTime, Local, Offset, TimeDelta, Utc};
use chrono_tz::Tz;
use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, futures::Stream};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    PollAlignment, PolledSource, ReadCadence, Source, source_loops::poll_loop,
};
use sottomano_toml_config::Config;

use super::{ClockGroup, ClockIndicatorMessage, TICK};

const ZONE_TIME_GLYPH: Phosphor = Phosphor::GlobeHemisphereWest(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneTime {
    pub time_zone: Tz,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Hash)]
pub struct ZoneTimeSource {
    pub zone: Tz,
}

impl Source for ZoneTimeSource {
    type Value = ZoneTime;
    type SourceError = Infallible;

    const NAME: &'static str = "Zone time";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for ZoneTimeSource {
    const POLL_PERIOD: Duration = TICK;
    const POLL_ALIGNMENT: PollAlignment = PollAlignment::WallClock;

    type PollState = ();

    fn poll(
        &self,
        _poll_state: &mut (),
    ) -> impl Future<Output = Result<ZoneTime, Self::SourceError>> + Send {
        let zone = &self.zone;
        ready(Ok(ZoneTime {
            time_zone: *zone,
            at: Clock::real().utc(),
        }))
    }
}

impl ZoneTime {
    fn there(self) -> DateTime<Tz> {
        self.at.with_timezone(&self.time_zone)
    }

    fn here(self) -> DateTime<Local> {
        self.at.with_timezone(&Local)
    }

    fn seconds_ahead_of_local(self) -> i32 {
        self.there().offset().fix().local_minus_utc() - self.here().offset().local_minus_utc()
    }

    fn day_relative_to_local(self) -> &'static str {
        match self.there().date_naive().cmp(&self.here().date_naive()) {
            Ordering::Less => "Previous day",
            Ordering::Equal => "Same day",
            Ordering::Greater => "Next day",
        }
    }
}

impl From<&ZoneTime> for SectionBody {
    fn from(zone_time: &ZoneTime) -> Self {
        let there = zone_time.there();
        SectionBody::from(dictionary_table([
            LabeledValue::new("Zone", zone_time.time_zone.name().to_owned()),
            LabeledValue::new("Abbreviation", there.format("%Z").to_string()),
            LabeledValue::new("UTC offset", there.format("%:z").to_string()),
            LabeledValue::new("Day", zone_time.day_relative_to_local().to_owned()),
            LabeledValue::new(
                "Offset from local",
                ValueCell::SignedDuration(TimeDelta::seconds(i64::from(
                    zone_time.seconds_ahead_of_local(),
                ))),
            ),
        ]))
    }
}

pub(super) fn city_name(zone: Tz) -> String {
    zone.name()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .replace('_', " ")
}

pub struct ZoneClock {
    pub state: ChildState,
    pub zone: Tz,
    pub time: LatestSourceValue<ZoneTimeSource>,
    pub sections: BTreeMap<ZoneClockSection, SectionNode<ZoneClock>>,
}

impl ZoneClock {
    pub(crate) fn listed_sections() -> BTreeMap<ZoneClockSection, SectionNode<ZoneClock>> {
        BTreeMap::from([(
            ZoneClockSection::Reading,
            SectionNode::<ZoneClock>::listed(
                ZoneTimeSource::NAME,
                |node, _input, _config, _clock| {
                    node.time.section(|reading| SectionBody::from(reading))
                },
            ),
        )])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ZoneClockSection {
    Reading,
}

impl From<Tz> for ZoneClock {
    fn from(zone: Tz) -> Self {
        Self {
            state: ChildState::default(),
            zone,
            time: LatestSourceValue::default(),
            sections: Self::listed_sections(),
        }
    }
}

impl Display for ZoneClock {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&city_name(self.zone))
    }
}

impl Index<ZoneClockSection> for ZoneClock {
    type Output = SectionNode<ZoneClock>;

    fn index(&self, section: ZoneClockSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ZoneClock {
    type ChildKey = ZoneClockSection;
    type Child = SectionNode<ZoneClock>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ();
    type Message = ClockIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ZoneClockSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ClockGroup> for ZoneClock {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ClockIndicatorMessage> {
        IconGlyph::from(ZONE_TIME_GLYPH).view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: (),
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ClockIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.time).view(config, |reading| {
            panel_figures(
                &config.theme.font,
                LocalizedTimeFormat::TimeOfDay
                    .format_in_own_zone(&reading.there(), config.calendar.locale),
            )
            .into()
        }))
    }

    fn update(
        &mut self,
        message: ClockIndicatorMessage,
        _input: (),
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ClockIndicatorMessage>> {
        if let ClockIndicatorMessage::ZoneTime(delivery) = message {
            self.time.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: (),
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ClockIndicatorMessage> {
        match liveness {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => {
                source_subscription(ZoneTimeSource { zone: self.zone })
                    .map(ClockIndicatorMessage::ZoneTime)
            }
        }
    }
}
