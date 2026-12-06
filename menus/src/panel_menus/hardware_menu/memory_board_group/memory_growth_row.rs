use std::time::Duration;

use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{localized_durations::duration_text, localized_quantities::Quantity},
    notification_toasts::{
        ongoing_toast::{SeverityToast, ToastBody},
        toast_body::definition_list,
    },
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::memory_growth_trend::{
        ExhaustionProjection, GrowingMemoryProcess, MemoryGrowth, MemoryUsageTrend,
    },
};
use sottomano_toml_config::severity::{Crossing, Severity};

use super::{MemoryBoardGroup, MemoryBoardGroupNode, MemoryBoardInteraction, MemoryBoardSource};
use crate::group_indicators::{
    group_indicator::{GroupIndicator, IndicatorRefresh},
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::GroupEvent,
    panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
};

const MEMORY_GROWTH_GLYPH: Phosphor = Phosphor::TrendUp(Weight::Regular);

fn growth_rate_text(growth_per_minute: bytesize::ByteSize, locale: Locale) -> String {
    format!(
        "+{}/min",
        Quantity::size(growth_per_minute).localized_text(locale)
    )
}

fn near_exhaustion(growth: &MemoryGrowth) -> Option<Duration> {
    match growth.trend {
        MemoryUsageTrend::Rising {
            exhaustion: ExhaustionProjection::FullWithin(remaining),
            ..
        } if growth.filling_severity() >= Severity::Warning => Some(remaining),
        MemoryUsageTrend::Steady | MemoryUsageTrend::Rising { .. } => None,
    }
}

fn growing_process_row(process: &GrowingMemoryProcess, locale: Locale) -> (String, String) {
    (
        process.name.clone(),
        growth_rate_text(process.growth_per_minute, locale),
    )
}

pub fn memory_growth_alert(growth: &MemoryGrowth, locale: Locale) -> IndicatorAlert {
    IndicatorAlert::of_severity(MemoryGrowth::NAME, growth.filling_severity())
        .limited_by(Crossing::Below, &growth.filling_limits, |remaining| {
            format!("{} until full", duration_text(*remaining, locale))
        })
        .with_state_toast(
            SeverityToast::new(Severity::Warning, "RAM filling fast")
                .with_body(growth_toast_body(growth, locale)),
        )
}

pub fn memory_growth_indicator(growth: &MemoryGrowth, locale: Locale) -> GroupIndicator<'_> {
    let label = match growth.trend {
        MemoryUsageTrend::Steady => "steady".to_owned(),
        MemoryUsageTrend::Rising {
            used_per_minute, ..
        } => growth_rate_text(used_per_minute, locale),
    };
    GroupIndicator::glyph_only(
        MemoryGrowth::NAME,
        Phosphor::TrendUp(Weight::Regular).into(),
    )
    .with_alert(memory_growth_alert(growth, locale))
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Labeled(label),
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_hover_card(Box::new(move |_| memory_growth_hover_card(growth)))
}

fn growth_toast_body(growth: &MemoryGrowth, locale: Locale) -> ToastBody {
    let exhaustion_indicator = near_exhaustion(growth)
        .map(|remaining| ("Full in".to_owned(), duration_text(remaining, locale)));
    let body_rows: Vec<(String, String)> = exhaustion_indicator
        .into_iter()
        .chain(
            growth
                .growing_processes
                .iter()
                .map(|process| growing_process_row(process, locale)),
        )
        .collect();
    if body_rows.is_empty() {
        return ToastBody::Bodiless;
    }
    ToastBody::from(definition_list(body_rows))
}

pub fn memory_growth_hover_card(growth: &MemoryGrowth) -> Vec<Section> {
    let trend_rows = [LabeledValue::new(
        "Growth per minute",
        match growth.trend {
            MemoryUsageTrend::Steady => ValueCell::from("steady".to_owned()),
            MemoryUsageTrend::Rising {
                used_per_minute, ..
            } => Quantity::size(used_per_minute).into(),
        },
    )]
    .into_iter()
    .chain(
        near_exhaustion(growth)
            .map(|remaining| LabeledValue::new("Full in", ValueCell::duration(remaining))),
    );
    let process_rows = growth.growing_processes.iter().map(|process| {
        LabeledValue::new(
            process.name.clone(),
            Quantity::size(process.growth_per_minute),
        )
    });
    [Section::new("Trend", dictionary_table(trend_rows))]
        .into_iter()
        .chain((!growth.growing_processes.is_empty()).then(|| {
            Section::new(
                "Growing fastest, per minute",
                dictionary_table(process_rows),
            )
        }))
        .collect()
}

impl MemoryBoardGroup {
    pub(super) fn memory_growth_rows(&self, locale: Locale) -> Vec<GroupIndicator<'_>> {
        self.memory_growth
            .indicator_rows(
                |held_snapshot| memory_growth_indicator(held_snapshot, locale).when_shown(),
                MEMORY_GROWTH_GLYPH.into(),
            )
            .into_iter()
            .map(|row| self.wired_memory_growth_indicator(row))
            .collect()
    }

    fn wired_memory_growth_indicator<'view>(
        &'view self,
        growth_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        growth_indicator
            .with_hover_card(Box::new(move |_| {
                self.memory_growth
                    .sections_described_by(memory_growth_hover_card)
            }))
            .refreshed_by(MemoryBoardInteraction::Refresh(MemoryBoardSource::Growth))
    }
}

pub struct MemoryGrowthRow<'model> {
    pub group: MemoryBoardGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for MemoryGrowthRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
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
