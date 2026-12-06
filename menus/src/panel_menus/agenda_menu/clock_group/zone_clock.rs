use std::{cmp::Ordering, convert::Infallible};

use chrono::{DateTime, Offset, TimeDelta};
use chrono_tz::Tz;
use iced::{Subscription, futures::Stream};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource, delivery_cadence_drivers::PeriodicPolling,
};
use sottomano_toml_config::Config;

use super::{ClockGroup, ClockInteraction, ClockMessage};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Absence, Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::agenda_menu::clock_group::TICK,
};

const ZONE_TIME_GLYPH: Phosphor = Phosphor::GlobeHemisphereWest(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoneTime {
    pub time_zone: Tz,
}

impl SnapshotSource for ZoneTime {
    type Error = Infallible;
    type StreamInputs = Tz;

    const NAME: &'static str = "Zone time";

    fn delivery_stream(zone: Tz) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        PeriodicPolling::every(TICK)
            .boundary_aligned_deliveries(move || ZoneTime { time_zone: zone })
    }
}

impl ZoneTime {
    fn there(self, clock: Clock) -> DateTime<Tz> {
        clock.utc().with_timezone(&self.time_zone)
    }

    fn seconds_ahead_of_local(self, clock: Clock) -> i32 {
        self.there(clock).offset().fix().local_minus_utc()
            - clock.local().offset().local_minus_utc()
    }

    fn day_relative_to_local(self, clock: Clock) -> &'static str {
        match self
            .there(clock)
            .date_naive()
            .cmp(&clock.local().date_naive())
        {
            Ordering::Less => "Previous day",
            Ordering::Equal => "Same day",
            Ordering::Greater => "Next day",
        }
    }
}

impl ZoneTime {
    pub(super) fn hover_card(self, clock: Clock) -> Vec<Section> {
        let there = self.there(clock);
        vec![Section::new(
            "Time zone",
            dictionary_table([
                LabeledValue::new("Zone", self.time_zone.name().to_owned()),
                LabeledValue::new("Abbreviation", there.format("%Z").to_string()),
                LabeledValue::new("UTC offset", there.format("%:z").to_string()),
                LabeledValue::new("Day", self.day_relative_to_local(clock).to_owned()),
                LabeledValue::new(
                    "Offset from local",
                    ValueCell::SignedDuration(TimeDelta::seconds(i64::from(
                        self.seconds_ahead_of_local(clock),
                    ))),
                ),
            ]),
        )]
    }
}

fn city_name(zone: Tz) -> String {
    zone.name()
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .replace('_', " ")
}

pub struct ZoneClock<'model> {
    pub clock_group: &'model ClockGroup,
    pub zone: Tz,
}

impl<'model> PanelNode<'model> for ZoneClock<'model> {
    type Message = ClockMessage;
    type Interaction = ClockInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(city_name(self.zone).into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(ZONE_TIME_GLYPH.into())
    }

    fn source(&self, _config: &Config) -> Subscription<ClockMessage> {
        snapshot_subscription::<ZoneTime>(self.zone)
            .with(self.zone)
            .map(|(zone, sample)| ClockMessage::Zone(zone, sample))
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        match self.clock_group.zone_time(self.zone) {
            Some(zone_time) => {
                zone_time.sections_described_by(|snapshot| snapshot.hover_card(clock))
            }
            None => Vec::new(),
        }
    }
}

impl<'model> Indicator<'model> for ZoneClock<'model> {
    type Reading = ZoneTime;

    fn reading(&self) -> Held<'model, ZoneTime> {
        match self.clock_group.zone_time(self.zone) {
            Some(zone_time) => Held::from(zone_time),
            None => Held::Absent(Absence {
                status_look: StatusLook {
                    activity: Activity::Pending,
                    ..StatusLook::default()
                },
                presence: Presence::Listed,
            }),
        }
    }

    fn readout(
        &self,
        zone_time: &'model ZoneTime,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                LocalizedTimeFormat::TimeOfDay
                    .format_in_own_zone(&zone_time.there(clock), config.calendar.locale),
            ),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<ClockMessage, ClockInteraction> {
        let zone = self.zone;
        Refresh::Fetch(
            first_delivery::<ZoneTime>(zone).map(move |sample| ClockMessage::Zone(zone, sample)),
        )
    }
}
