use std::convert::Infallible;

use chrono::Locale;
use iced::{Element, Subscription, futures::Stream};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_time::LocalizedTimeFormat,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource, delivery_cadence_drivers::PeriodicPolling,
};
use sottomano_toml_config::panel_menus::agenda_menu::LocalTimeConfig;

use super::{ClockGroup, ClockInteraction, ClockSource};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        agenda_menu::clock_group::{ClockGroupNode, TICK},
        menu_routing::PanelMenusMessage,
    },
};

const LOCAL_TIME_PIN_SETTING: &str = "panel_menus.agenda.clock.local_time.pin";

pub(super) const LOCAL_TIME_GLYPH: Phosphor = Phosphor::Clock(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime;

impl SnapshotSource for LocalTime {
    type Error = Infallible;
    type StreamInputs = ();

    const NAME: &'static str = "Local time";

    fn delivery_stream((): ()) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        PeriodicPolling::every(TICK).boundary_aligned_deliveries(|| LocalTime)
    }
}

impl LocalTime {
    pub(super) fn indicator<'indicator>(
        clock: Clock,
        locale: Locale,
    ) -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only(Self::NAME, Phosphor::Clock(Weight::Regular).into())
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(
                    LocalizedTimeFormat::TimeOfDay.format(&clock.local(), locale),
                ),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(Self::hover_card))
    }

    pub(super) fn hover_card(clock: Clock) -> Vec<Section> {
        let local = clock.local();
        vec![Section::new(
            "Relative to UTC",
            dictionary_table([
                LabeledValue::new("UTC offset", local.format("%:z").to_string()),
                LabeledValue::new("Unix time", local.timestamp().to_string()),
            ]),
        )]
    }
}

impl ClockGroup {
    pub(super) fn local_time_rows(
        &self,
        config: &LocalTimeConfig,
        clock: Clock,
        locale: Locale,
    ) -> Vec<GroupIndicator<'_>> {
        self.time
            .indicator_rows(
                |_| vec![LocalTime::indicator(clock, locale)],
                LOCAL_TIME_GLYPH.into(),
            )
            .into_iter()
            .map(|time_row| {
                self.wired_local_time_indicator(time_row)
                    .pin_forced_by(config.pin, LOCAL_TIME_PIN_SETTING)
            })
            .collect()
    }

    pub(super) fn wired_local_time_indicator<'view>(
        &'view self,
        time_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        time_indicator
            .with_hover_card(Box::new(|card_clock| {
                self.time
                    .sections_described_by(|_| LocalTime::hover_card(card_clock))
            }))
            .refreshed_by(ClockInteraction::Refresh(ClockSource::LocalTime))
    }
}

pub struct LocalTimeRow<'model> {
    pub group: ClockGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for LocalTimeRow<'model> {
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
