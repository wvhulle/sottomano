use std::{convert::Infallible, time::Duration};

use chrono::{DateTime, Datelike, LocalResult, Locale, NaiveTime, Offset, TimeZone, Utc};
use iced::{
    Element, Subscription,
    futures::{Stream, StreamExt, stream},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::{SnapshotDelivery, SnapshotSource};
use tokio::time::sleep;

use super::{ClockGroup, ClockInteraction, ClockSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{agenda_menu::clock_group::ClockGroupNode, menu_routing::PanelMenusMessage},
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
    pub(super) fn indicator<'indicator>(
        clock: Clock,
        locale: Locale,
    ) -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only(Self::NAME, Phosphor::CalendarBlank(Weight::Regular).into())
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(
                    LocalizedTimeFormat::Date.format(&clock.local(), locale),
                ),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(Self::hover_card))
    }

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

impl ClockGroup {
    pub(super) fn local_date_rows(&self, clock: Clock, locale: Locale) -> Vec<GroupIndicator<'_>> {
        self.date
            .indicator_rows(
                |_| LocalDate::indicator(clock, locale).when_shown(),
                LOCAL_DATE_GLYPH.into(),
            )
            .into_iter()
            .map(|date_row| self.wired_local_date_indicator(date_row))
            .collect()
    }

    fn wired_local_date_indicator<'view>(
        &'view self,
        date_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        date_indicator
            .with_hover_card(Box::new(|card_clock| {
                self.date
                    .sections_described_by(|_| LocalDate::hover_card(card_clock))
            }))
            .refreshed_by(ClockInteraction::Refresh(ClockSource::LocalDate))
    }
}

pub struct LocalDateRow<'model> {
    pub group: ClockGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for LocalDateRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
