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
        openrouter_credits::{OpenRouterSpend, SpanSpend},
        usage_quota::Quota,
    },
};
use sottomano_toml_config::Config;

use super::{OpenRouterCreditGroup, OpenRouterCreditSource, credit_refresh_interaction};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::services_menu::{
        openrouter_credit_group::{OpenRouterCreditInteraction, OpenRouterCreditMessage},
        spend_forecast_basis::{
            MONTH_HEADING_FORMAT, WEEK_HEADING_FORMAT, monthly_budget_entry,
            spend_forecast_basis_section,
        },
    },
};

pub(crate) fn spend_panel_visibility(spend: &OpenRouterSpend) -> Presence {
    if spend.month.models.total().is_positive() {
        Presence::Listed
    } else {
        Presence::Unlisted
    }
}

pub(crate) fn spend_alert(spend: &OpenRouterSpend, clock: Clock) -> IndicatorAlert {
    let quotas = spend.quotas(clock.utc());
    let severity = Quota::worst_severity(&quotas).map_or(spend.daily_severity(), |monthly| {
        monthly.max(spend.daily_severity())
    });
    IndicatorAlert::of_severity(OpenRouterSpend::NAME, severity).with_quota_windows(quotas)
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

pub struct CreditSpend<'model> {
    pub group: &'model OpenRouterCreditGroup,
}

impl<'model> PanelNode<'model> for CreditSpend<'model> {
    type Message = OpenRouterCreditMessage;
    type Interaction = OpenRouterCreditInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(OpenRouterSpend::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Coins(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.group
            .spend
            .sections_described_by(|snapshot| spend_hover_card(snapshot, clock))
    }
}

impl<'model> Indicator<'model> for CreditSpend<'model> {
    type Reading = OpenRouterSpend;

    fn reading(&self) -> Held<'model, OpenRouterSpend> {
        Held::from(&self.group.spend)
    }

    fn readout(
        &self,
        spend: &'model OpenRouterSpend,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let today = spend.today.models.total();
        IndicatorReadout {
            label: if today.is_positive() {
                ReadoutLabel::Labeled(format!("{} today", spend_text(&today)))
            } else {
                ReadoutLabel::Unlabeled
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        spend: &'model OpenRouterSpend,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        spend_alert(spend, clock)
    }

    fn refresh(
        &self,
        _config: &Config,
    ) -> Refresh<OpenRouterCreditMessage, OpenRouterCreditInteraction> {
        Refresh::Interaction(credit_refresh_interaction(OpenRouterCreditSource::Spend))
    }
}
