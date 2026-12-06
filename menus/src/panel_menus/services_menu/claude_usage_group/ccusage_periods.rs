use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        ccusage_cli_reports::Period, claude_usage::ClaudeCcusagePeriods, usage_quota::Quota,
    },
};
use sottomano_toml_config::Config;

use super::{ClaudeLocalSource, ClaudeUsageGroup, ClaudeUsageInteraction, ClaudeUsageMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::services_menu::{
        spend_forecast_basis::{
            MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry,
            spend_forecast_basis_section,
        },
        spend_to_level::level_from_cost,
    },
};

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

pub struct ClaudeCcusagePeriodsNode<'model> {
    pub group: &'model ClaudeUsageGroup,
}

impl<'model> PanelNode<'model> for ClaudeCcusagePeriodsNode<'model> {
    type Message = ClaudeUsageMessage;
    type Interaction = ClaudeUsageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(ClaudeCcusagePeriods::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::CalendarDots(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.group
            .ccusage_periods
            .sections_described_by(|snapshot| claude_ccusage_periods_hover_card(snapshot, clock))
    }
}

impl<'model> Indicator<'model> for ClaudeCcusagePeriodsNode<'model> {
    type Reading = ClaudeCcusagePeriods;

    fn reading(&self) -> Held<'model, ClaudeCcusagePeriods> {
        Held::from(&self.group.ccusage_periods)
    }

    fn readout(
        &self,
        periods: &'model ClaudeCcusagePeriods,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{} today",
                spend_text(&periods.recent.today.usage.cost)
            )),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        periods: &'model ClaudeCcusagePeriods,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        claude_ccusage_periods_alert(periods, clock)
    }

    fn refresh(&self, _config: &Config) -> Refresh<ClaudeUsageMessage, ClaudeUsageInteraction> {
        Refresh::Interaction(ClaudeUsageInteraction::Refresh(
            ClaudeLocalSource::CcusagePeriods,
        ))
    }
}
