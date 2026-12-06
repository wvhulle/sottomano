use rust_decimal::Decimal;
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
        ccusage_cli_reports::UsageActivity, copilot_usage::CopilotCcusage, spend_money::usd,
        usage_quota::Quota,
    },
};
use sottomano_toml_config::Config;

use super::{CopilotUsageGroup, CopilotUsageInteraction, CopilotUsageMessage};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::services_menu::{
        spend_forecast_basis::MONTH_HEADING_FORMAT, spend_to_level::level_from_cost,
    },
};

pub fn copilot_ccusage_panel_visibility(ccusage: &CopilotCcusage) -> Presence {
    if ccusage.period.usage.activity() == UsageActivity::Active {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

pub fn copilot_ccusage_alert(ccusage: &CopilotCcusage, clock: Clock) -> IndicatorAlert {
    let quotas = ccusage.quotas(clock.utc());
    let severity = Quota::worst_severity(&quotas)
        .unwrap_or_else(|| level_from_cost(&ccusage.period.usage.cost));
    IndicatorAlert::of_severity(CopilotCcusage::NAME, severity).with_quota_windows(quotas)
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

pub struct CopilotCliSpend<'model> {
    pub group: &'model CopilotUsageGroup,
}

impl<'model> PanelNode<'model> for CopilotCliSpend<'model> {
    type Message = CopilotUsageMessage;
    type Interaction = CopilotUsageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(CopilotCcusage::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::TerminalWindow(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.group
            .cli
            .sections_described_by(copilot_ccusage_hover_card)
    }
}

impl<'model> Indicator<'model> for CopilotCliSpend<'model> {
    type Reading = CopilotCcusage;

    fn reading(&self) -> Held<'model, CopilotCcusage> {
        Held::from(&self.group.cli)
    }

    fn listed(&self, ccusage: &'model CopilotCcusage) -> Presence {
        copilot_ccusage_panel_visibility(ccusage)
    }

    fn readout(
        &self,
        ccusage: &'model CopilotCcusage,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(if ccusage.period.usage.cost.is_positive() {
                format!("{} cli", spend_text(&ccusage.period.usage.cost))
            } else {
                "cli".to_owned()
            }),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        ccusage: &'model CopilotCcusage,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        copilot_ccusage_alert(ccusage, clock)
    }

    fn refresh(&self, _config: &Config) -> Refresh<CopilotUsageMessage, CopilotUsageInteraction> {
        Refresh::Interaction(CopilotUsageInteraction::RefreshCli)
    }
}
