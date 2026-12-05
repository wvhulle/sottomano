use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        ccusage_cli_reports::Period, claude_usage::ClaudeCcusagePeriods, usage_quota::Quota,
    },
};

use super::{ClaudeLocalSource, ClaudeUsageGroup, ClaudeUsageInteraction};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::IndicatorListing,
    },
    panel_menus::services_menu::{
        spend_forecast_basis::{
            MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry,
            spend_forecast_basis_section,
        },
        spend_to_level::level_from_cost,
    },
};

pub(crate) const CLAUDE_CCUSAGE_PERIODS_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::CalendarDots(Weight::Regular));

pub fn claude_ccusage_periods_alert(
    periods: &ClaudeCcusagePeriods,
    clock: Clock,
) -> IndicatorAlert {
    let quota_windows = periods.quotas(clock.utc());
    let severity = Quota::worst_severity(&quota_windows)
        .unwrap_or_else(|| level_from_cost(&periods.recent.today.usage.cost));
    IndicatorAlert::of_severity(ClaudeCcusagePeriods::NAME, severity)
        .with_quota_windows(quota_windows)
}

pub fn claude_ccusage_periods_indicator(
    periods: &ClaudeCcusagePeriods,
    clock: Clock,
) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        ClaudeCcusagePeriods::NAME,
        Phosphor::CalendarDots(Weight::Regular).into(),
    )
    .with_alert(claude_ccusage_periods_alert(periods, clock))
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Labeled(format!(
            "{} today",
            spend_text(&periods.recent.today.usage.cost)
        )),
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_hover_card(Box::new(move |card_clock| {
        claude_ccusage_periods_hover_card(periods, card_clock)
    }))
}

pub fn claude_ccusage_periods_hover_card(
    periods: &ClaudeCcusagePeriods,
    clock: Clock,
) -> Vec<Section> {
    let recent = &periods.recent;
    let now = clock.local();
    let period_section = |title: String, period: &Period, threshold: Option<LabeledValue>| {
        let projected = period
            .projected_cost(now)
            .map(|cost| LabeledValue::new("Projected Cost", Quantity::spend(cost)));
        Section::new(
            title,
            dictionary_table(
                [
                    Some(LabeledValue::new(
                        "Cost",
                        Quantity::spend(period.usage.cost),
                    )),
                    projected,
                    threshold,
                    Some(LabeledValue::new(
                        "Tokens",
                        Quantity::compact_count(period.usage.tokens),
                    )),
                    Some(LabeledValue::new("Models", period.usage.models.to_string())),
                ]
                .into_iter()
                .flatten(),
            ),
        )
    };
    vec![
        spend_forecast_basis_section([
            LabeledValue::new("Source", "ccusage, local Claude Code logs"),
            LabeledValue::new("Cost Basis", "API list prices"),
        ]),
        period_section("Today".to_owned(), &recent.today, None),
        period_section(
            recent
                .week
                .span
                .since
                .format(WEEK_HEADING_FORMAT)
                .to_string(),
            &recent.week,
            None,
        ),
        period_section(
            recent
                .month
                .span
                .since
                .format(MONTH_HEADING_FORMAT)
                .to_string(),
            &recent.month,
            Some(monthly_budget_entry(
                &periods.budget,
                &recent.month.usage.cost,
                recent.month.projected_cost(now),
            )),
        ),
    ]
}

impl ClaudeUsageGroup {
    pub(super) fn ccusage_periods_listing(&self, clock: Clock) -> IndicatorListing<'_> {
        self.ccusage_periods
            .indicator_listing(
                |held_snapshot| claude_ccusage_periods_indicator(held_snapshot, clock).when_shown(),
                CLAUDE_CCUSAGE_PERIODS_FALLBACK_GLYPH,
            )
            .map_indicators(|row| self.ccusage_periods_indicator(row))
    }

    fn ccusage_periods_indicator<'view>(
        &'view self,
        periods_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        periods_indicator
            .with_hover_card(Box::new(move |card_clock| {
                self.ccusage_periods.sections_described_by(|snapshot| {
                    claude_ccusage_periods_hover_card(snapshot, card_clock)
                })
            }))
            .refreshed_by(ClaudeUsageInteraction::Refresh(
                ClaudeLocalSource::CcusagePeriods,
            ))
    }
}
