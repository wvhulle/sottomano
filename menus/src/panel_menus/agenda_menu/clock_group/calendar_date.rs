use std::{convert::Infallible, time::Duration};

use chrono::{DateTime, Datelike, LocalResult, NaiveTime, Offset, TimeZone, Utc};
use iced::futures::{Stream, StreamExt, stream};
use sottomano_surfaces::{
    background_runtime::{background_work::first_delivery, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::{SnapshotDelivery, SnapshotSource};
use sottomano_toml_config::Config;
use tokio::time::sleep;

use super::{ClockGroup, ClockInteraction, ClockMessage};
use crate::group_indicators::{
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Refresh},
};

const LOCAL_DATE_GLYPH: Phosphor = Phosphor::CalendarBlank(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalDate;

impl SnapshotSource for LocalDate {
    type Error = Infallible;
    type StreamInputs = ();

    const NAME: &'static str = "Local date";

    fn delivery_stream((): ()) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        stream::once(async { SnapshotDelivery::live_push(Ok(LocalDate)) }).chain(stream::unfold(
            (),
            |()| async {
                sleep(until_next_midnight(&Clock::real().local())).await;
                Some((SnapshotDelivery::live_push(Ok(LocalDate)), ()))
            },
        ))
    }
}

fn until_next_midnight<Zone: TimeZone>(now: &DateTime<Zone>) -> Duration {
    let next_day_start = now
        .date_naive()
        .succ_opt()
        .expect("the calendar has a day after today")
        .and_time(NaiveTime::MIN);
    let next_midnight = match now.timezone().from_local_datetime(&next_day_start) {
        LocalResult::Single(midnight) | LocalResult::Ambiguous(midnight, _) => {
            midnight.with_timezone(&Utc)
        }
        LocalResult::None => now
            .offset()
            .fix()
            .from_local_datetime(&next_day_start)
            .single()
            .expect("a fixed offset maps every local time to one instant")
            .with_timezone(&Utc),
    };
    (next_midnight - now.with_timezone(&Utc))
        .to_std()
        .expect("the next midnight lies after now")
}

impl LocalDate {
    pub(super) fn hover_card(clock: Clock) -> Vec<Section> {
        let local = clock.local();
        vec![Section::new(
            "Calendar",
            dictionary_table([
                LabeledValue::new(
                    "Weekday",
                    ValueCell::Time {
                        at: local.with_timezone(&Utc),
                        format: LocalizedTimeFormat::Weekday,
                    },
                ),
                LabeledValue::new("Week", local.iso_week().week().to_string()),
                LabeledValue::new("Day of year", local.ordinal().to_string()),
            ]),
        )]
    }
}

pub struct CalendarDate<'model> {
    pub clock_group: &'model ClockGroup,
}

impl<'model> PanelNode<'model> for CalendarDate<'model> {
    type Message = ClockMessage;
    type Interaction = ClockInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(LocalDate::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(LOCAL_DATE_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.clock_group
            .date
            .sections_described_by(|_| LocalDate::hover_card(clock))
    }
}

impl<'model> Indicator<'model> for CalendarDate<'model> {
    type Reading = LocalDate;

    fn reading(&self) -> Held<'model, LocalDate> {
        Held::from(&self.clock_group.date)
    }

    fn readout(
        &self,
        _date: &'model LocalDate,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                LocalizedTimeFormat::Date.format(&clock.local(), config.calendar.locale),
            ),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<ClockMessage, ClockInteraction> {
        Refresh::Fetch(first_delivery::<LocalDate>(()).map(ClockMessage::Date))
    }
}
