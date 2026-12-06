use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, SectionTitle, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::{amount_text::spend_text, localized_quantities::Quantity},
};
use sottomano_system_readings::{
    SnapshotSource,
    ai_usage_spend::{
        openrouter_credits::{CreditStanding, KeyLimit, LimitReset, OpenRouterStrictBudget},
        spend_money::Money,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{OpenRouterCreditGroup, OpenRouterCreditSource, credit_refresh_interaction};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::services_menu::openrouter_credit_group::{
        OpenRouterCreditInteraction, OpenRouterCreditMessage,
    },
};

pub(crate) fn strict_budget_panel_visibility(budget: &OpenRouterStrictBudget) -> Presence {
    if budget.credits.total.is_positive() || !budget.key_limits.is_empty() {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

pub(crate) fn strict_budget_hover_card(budget: &OpenRouterStrictBudget) -> Vec<Section> {
    [Section::new(
        "Credits",
        dictionary_table([
            remaining_entry(budget.credits.remaining()),
            LabeledValue::new("Lifetime Purchased", Quantity::spend(budget.credits.total)),
        ]),
    )]
    .into_iter()
    .chain(budget.key_limits.iter().map(key_limit_section))
    .collect()
}

fn key_limit_section(key_limit: &KeyLimit) -> Section {
    let mut limit_rows = vec![
        LabeledValue::new("Limit", Quantity::spend(key_limit.limit)),
        remaining_entry(key_limit.remaining),
    ];
    match key_limit.reset {
        LimitReset::Daily => limit_rows.push(LabeledValue::new("Resets", "daily")),
        LimitReset::Weekly => limit_rows.push(LabeledValue::new("Resets", "weekly")),
        LimitReset::Monthly => limit_rows.push(LabeledValue::new("Resets", "monthly")),
        LimitReset::Never => {}
    }
    Section::new(
        SectionTitle::captioned(key_limit.name.as_str(), "API key limit"),
        dictionary_table(limit_rows),
    )
}

fn remaining_entry(remaining: Money) -> LabeledValue {
    let entry = LabeledValue::new("Remaining", Quantity::spend(remaining));
    if remaining.is_positive() {
        entry
    } else {
        entry.level(Severity::Critical)
    }
}

pub struct StrictBudget<'model> {
    pub group: &'model OpenRouterCreditGroup,
}

impl<'model> PanelNode<'model> for StrictBudget<'model> {
    type Message = OpenRouterCreditMessage;
    type Interaction = OpenRouterCreditInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(OpenRouterStrictBudget::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Wallet(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.group
            .strict_budget
            .sections_described_by(strict_budget_hover_card)
    }
}

impl<'model> Indicator<'model> for StrictBudget<'model> {
    type Reading = OpenRouterStrictBudget;

    fn reading(&self) -> Held<'model, OpenRouterStrictBudget> {
        Held::from(&self.group.strict_budget)
    }

    fn listed(&self, budget: &'model OpenRouterStrictBudget) -> Presence {
        strict_budget_panel_visibility(budget)
    }

    fn readout(
        &self,
        budget: &'model OpenRouterStrictBudget,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{} left",
                spend_text(&budget.tightest_remaining())
            )),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        budget: &'model OpenRouterStrictBudget,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            OpenRouterStrictBudget::NAME,
            match budget.credit_standing() {
                CreditStanding::Exhausted => Severity::Critical,
                CreditStanding::Remaining => Severity::Normal,
            },
        )
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<OpenRouterCreditMessage, OpenRouterCreditInteraction> {
        Refresh::Interaction(credit_refresh_interaction(
            OpenRouterCreditSource::StrictBudget,
        ))
    }
}
