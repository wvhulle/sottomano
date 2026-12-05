use rust_decimal::Decimal;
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
        ccusage_cli_reports::UsageActivity, copilot_usage::CopilotCcusage, spend_money::usd,
        usage_quota::Quota,
    },
};

use super::{CopilotUsageGroup, CopilotUsageInteraction};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, PanelVisibility},
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::IndicatorListing,
    },
    panel_menus::services_menu::{
        spend_forecast_basis::MONTH_HEADING_FORMAT, spend_to_level::level_from_cost,
    },
};

pub(crate) const COPILOT_CCUSAGE_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::Phosphor(Phosphor::TerminalWindow(Weight::Regular));

pub fn copilot_ccusage_panel_visibility(ccusage: &CopilotCcusage) -> PanelVisibility {
    if ccusage.period.usage.activity() == UsageActivity::Active {
        PanelVisibility::Shown
    } else {
        PanelVisibility::Hidden
    }
}

pub fn copilot_ccusage_alert(ccusage: &CopilotCcusage, clock: Clock) -> IndicatorAlert {
    let quotas = ccusage.quotas(clock.utc());
    let severity = Quota::worst_severity(&quotas)
        .unwrap_or_else(|| level_from_cost(&ccusage.period.usage.cost));
    IndicatorAlert::of_severity(CopilotCcusage::NAME, severity).with_quota_windows(quotas)
}

pub fn copilot_ccusage_indicator(ccusage: &CopilotCcusage, clock: Clock) -> GroupIndicator<'_> {
    let label = if ccusage.period.usage.cost.is_positive() {
        format!("{} cli", spend_text(&ccusage.period.usage.cost))
    } else {
        "cli".to_owned()
    };
    GroupIndicator::glyph_only(
        CopilotCcusage::NAME,
        Phosphor::TerminalWindow(Weight::Regular).into(),
    )
    .with_alert(copilot_ccusage_alert(ccusage, clock))
    .with_readout(IndicatorReadout {
        label: ReadoutLabel::Labeled(label),
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_panel_visibility(copilot_ccusage_panel_visibility(ccusage))
    .with_hover_card(Box::new(move |_| copilot_ccusage_hover_card(ccusage)))
}

pub fn copilot_ccusage_hover_card(ccusage: &CopilotCcusage) -> Vec<Section> {
    let usage = &ccusage.period.usage;
    vec![
        Section::new(
            "Subscription",
            dictionary_table(
                [
                    LabeledValue::new("Plan", "copilot-cli"),
                    LabeledValue::new("Source", "ccusage, local CLI session data"),
                ]
                .into_iter()
                .chain([LabeledValue::new(
                    "Monthly Budget",
                    Quantity::spend(usd(Decimal::from(ccusage.budget.monthly_limit_usd))),
                )]),
            ),
        ),
        Section::new(
            ccusage
                .period
                .span
                .since
                .format(MONTH_HEADING_FORMAT)
                .to_string(),
            dictionary_table([
                LabeledValue::new("Tokens", Quantity::count(usage.tokens)),
                LabeledValue::new("Cost", Quantity::spend(usage.cost)),
                LabeledValue::new("Models", usage.models.to_string()),
            ]),
        ),
    ]
}

impl CopilotUsageGroup {
    pub(super) fn cli_spend_listing(&self, clock: Clock) -> IndicatorListing<'_> {
        self.cli
            .indicator_listing(
                |held_snapshot| copilot_ccusage_indicator(held_snapshot, clock).when_shown(),
                COPILOT_CCUSAGE_FALLBACK_GLYPH,
            )
            .map_indicators(|row| self.cli_indicator(row))
    }

    fn cli_indicator<'view>(&'view self, cli_row: GroupIndicator<'view>) -> GroupIndicator<'view> {
        cli_row
            .with_hover_card(Box::new(move |_| {
                self.cli.sections_described_by(copilot_ccusage_hover_card)
            }))
            .refreshed_by(CopilotUsageInteraction::RefreshCli)
    }
}
