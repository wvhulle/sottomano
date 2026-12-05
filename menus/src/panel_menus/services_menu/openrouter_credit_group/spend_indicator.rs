use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        openrouter_credits::{OpenRouterSpend, SpanSpend},
        usage_quota::Quota,
    },
};

use super::{OpenRouterCreditGroup, OpenRouterCreditSource, credit_refresh_interaction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, PanelVisibility},
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::IndicatorListing,
    },
    panel_menus::services_menu::spend_forecast_basis::{
        MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry,
        spend_forecast_basis_section,
    },
};

pub(crate) fn spend_panel_visibility(spend: &OpenRouterSpend) -> PanelVisibility {
    if spend.month.models.total().is_positive() {
        PanelVisibility::Shown
    } else {
        PanelVisibility::Hidden
    }
}

pub(crate) fn spend_alert(spend: &OpenRouterSpend, clock: Clock) -> IndicatorAlert {
    let quotas = spend.quotas(clock.utc());
    let severity = Quota::worst_severity(&quotas).map_or(spend.daily_severity(), |monthly| {
        monthly.max(spend.daily_severity())
    });
    IndicatorAlert::of_severity(OpenRouterSpend::NAME, severity).with_quota_windows(quotas)
}

pub(crate) fn spend_indicator(spend: &OpenRouterSpend, clock: Clock) -> GroupIndicator<'_> {
    let today = spend.today.models.total();
    let label = if today.is_positive() {
        ReadoutLabel::Labeled(format!("{} today", spend_text(&today)))
    } else {
        ReadoutLabel::Unlabeled
    };
    GroupIndicator::glyph_only(
        OpenRouterSpend::NAME,
        Phosphor::Coins(Weight::Regular).into(),
    )
    .with_alert(spend_alert(spend, clock))
    .with_readout(IndicatorReadout {
        label,
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_panel_visibility(spend_panel_visibility(spend))
    .with_hover_card(Box::new(move |card_clock| {
        spend_hover_card(spend, card_clock)
    }))
}

pub(crate) fn spend_hover_card(spend: &OpenRouterSpend, clock: Clock) -> Vec<Section> {
    let now = clock.local();
    let daily_warning = LabeledValue::new("Daily Warning", Quantity::spend(spend.daily_warning()))
        .level(spend.daily_severity());
    let monthly_budget = monthly_budget_entry(
        &spend.budget,
        &spend.month.models.total(),
        spend.month.projected_cost(now),
    );
    let span_section = |title: String, spent: &SpanSpend, threshold: Option<LabeledValue>| {
        let projected = spent
            .projected_cost(now)
            .map(|cost| LabeledValue::new("Projected Cost", Quantity::spend(cost)));
        Section::new(
            title,
            dictionary_table(
                [
                    Some(LabeledValue::new(
                        "Cost",
                        Quantity::spend(spent.models.total()),
                    )),
                    projected,
                    threshold,
                ]
                .into_iter()
                .flatten(),
            ),
        )
    };
    vec![
        spend_forecast_basis_section([LabeledValue::new("Source", "OpenRouter analytics")]),
        span_section("Today".to_owned(), &spend.today, Some(daily_warning)),
        span_section(
            spend
                .week
                .span
                .since
                .format(WEEK_HEADING_FORMAT)
                .to_string(),
            &spend.week,
            None,
        ),
        span_section(
            spend
                .month
                .span
                .since
                .format(MONTH_HEADING_FORMAT)
                .to_string(),
            &spend.month,
            Some(monthly_budget),
        ),
    ]
}

impl OpenRouterCreditGroup {
    pub(super) fn spend_listing(&self, clock: Clock) -> IndicatorListing<'_> {
        self.spend
            .indicator_listing(
                |held_snapshot| vec![spend_indicator(held_snapshot, clock)],
                Phosphor::Coins(Weight::Regular).into(),
            )
            .map_indicators(|row| self.wired_spend_indicator(row))
    }

    pub(super) fn wired_spend_indicator<'view>(
        &'view self,
        spend_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        spend_row
            .with_hover_card(Box::new(move |card_clock| {
                self.spend
                    .sections_described_by(|snapshot| spend_hover_card(snapshot, card_clock))
            }))
            .refreshed_by(credit_refresh_interaction(OpenRouterCreditSource::Spend))
    }
}
