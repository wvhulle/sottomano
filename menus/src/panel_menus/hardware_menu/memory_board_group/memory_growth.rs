use std::time::Duration;

use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::{background_work::first_delivery, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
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
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};

use super::{MemoryBoardGroup, MemoryBoardInteraction, MemoryBoardMessage};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Refresh},
};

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

pub struct MemoryGrowthTrend<'model> {
    pub memory_board: &'model MemoryBoardGroup,
}

impl<'model> PanelNode<'model> for MemoryGrowthTrend<'model> {
    type Message = MemoryBoardMessage;
    type Interaction = MemoryBoardInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(MemoryGrowth::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::TrendUp(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.memory_board
            .memory_growth
            .sections_described_by(memory_growth_hover_card)
    }
}

impl<'model> Indicator<'model> for MemoryGrowthTrend<'model> {
    type Reading = MemoryGrowth;

    fn reading(&self) -> Held<'model, MemoryGrowth> {
        Held::from(&self.memory_board.memory_growth)
    }

    fn readout(
        &self,
        growth: &'model MemoryGrowth,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(match growth.trend {
                MemoryUsageTrend::Steady => "steady".to_owned(),
                MemoryUsageTrend::Rising {
                    used_per_minute, ..
                } => growth_rate_text(used_per_minute, config.calendar.locale),
            }),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        growth: &'model MemoryGrowth,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        memory_growth_alert(growth, config.calendar.locale)
    }

    fn refresh(&self, config: &Config) -> Refresh<MemoryBoardMessage, MemoryBoardInteraction> {
        Refresh::Fetch(
            first_delivery::<MemoryGrowth>(
                config
                    .panel_menus
                    .hardware
                    .memory_board
                    .growth_trend
                    .clone(),
            )
            .map(MemoryBoardMessage::MemoryGrowth),
        )
    }
}
