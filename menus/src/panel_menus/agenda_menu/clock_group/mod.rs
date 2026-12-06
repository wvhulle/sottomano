use sottomano_surfaces::indicator_group_identity::{IndicatorGroupIdentity, NodeName};
use sottomano_toml_config::Config;

use self::{calendar_date::CalendarDate, time_of_day::TimeOfDay, zone_clock::ZoneClock};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod calendar_date;
pub(crate) mod time_of_day;
mod zone_clock;

use std::time::Duration;

use chrono_tz::Tz;
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::SnapshotDelivery;

use self::{calendar_date::LocalDate, time_of_day::LocalTime, zone_clock::ZoneTime};
use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

pub const TICK: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy)]
pub enum ClockInteraction {}

#[derive(Default)]
pub struct ClockGroup {
    time: SubscribedSnapshot<LocalTime>,
    date: SubscribedSnapshot<LocalDate>,
    zone_times: Vec<(Tz, SubscribedSnapshot<ZoneTime>)>,
}

#[derive(Debug)]
pub enum ClockMessage {
    Time(SnapshotDelivery<LocalTime>),
    Date(SnapshotDelivery<LocalDate>),
    Zone(Tz, SnapshotDelivery<ZoneTime>),
}

impl ClockGroup {
    pub fn update(&mut self, message: ClockMessage, clock: Clock) -> Task<ClockMessage> {
        match message {
            ClockMessage::Time(sample) => self.time.receive(sample, clock),
            ClockMessage::Date(sample) => self.date.receive(sample, clock),
            ClockMessage::Zone(zone, sample) => {
                self.zone_time_mut(zone).receive(sample, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: ClockInteraction) -> Task<ClockMessage> {
        match interaction {}
    }

    pub fn subscription(&self) -> Subscription<ClockMessage> {
        Subscription::batch([
            snapshot_subscription::<LocalTime>(()).map(ClockMessage::Time),
            snapshot_subscription::<LocalDate>(()).map(ClockMessage::Date),
        ])
    }

    fn zone_time_mut(&mut self, zone: Tz) -> &mut SubscribedSnapshot<ZoneTime> {
        let position = self
            .zone_times
            .iter()
            .position(|(known, _)| *known == zone)
            .unwrap_or_else(|| {
                self.zone_times.push((zone, SubscribedSnapshot::default()));
                self.zone_times.len() - 1
            });
        &mut self.zone_times[position].1
    }
}

impl ClockGroup {
    pub(super) fn zone_time(&self, zone: Tz) -> Option<&SubscribedSnapshot<ZoneTime>> {
        self.zone_times
            .iter()
            .find(|known| known.0 == zone)
            .map(|known| &known.1)
    }
}

impl<'model> PanelNode<'model> for &'model ClockGroup {
    type Message = ClockMessage;
    type Interaction = ClockInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Clock.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Watch(Weight::Regular).into())
    }

    fn children(&self, config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let clock_group = *self;
        [
            ErasedIndicator(TimeOfDay { clock_group }).into(),
            ErasedIndicator(CalendarDate { clock_group }).into(),
        ]
        .into_iter()
        .chain(config.calendar.other_time_zones.iter().map(|zone| {
            ErasedIndicator(ZoneClock {
                clock_group,
                zone: *zone,
            })
            .into()
        }))
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model ClockGroup {
    type Headline = ErasedIndicator<TimeOfDay<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Clock)
    }

    fn headline(&self) -> ErasedIndicator<TimeOfDay<'model>> {
        ErasedIndicator(TimeOfDay { clock_group: self })
    }
}
