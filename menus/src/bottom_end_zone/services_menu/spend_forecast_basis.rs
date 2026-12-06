use rust_decimal::Decimal;
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::ai_usage_spend::{
    calendar_spend_forecast::SpendBudget,
    spend_money::{Money, usd},
};
use sottomano_toml_config::severity::Severity;

pub const WEEK_HEADING_FORMAT: &str = "Week Since %a %-d %b";

pub const MONTH_HEADING_FORMAT: &str = "%B";

pub fn spend_forecast_basis_section(sources: impl IntoIterator<Item = LabeledValue>) -> Section {
    Section::new(
        "Forecast Basis",
        dictionary_table(sources.into_iter().chain([LabeledValue::new(
            "Projection",
            "cost per hour elapsed so far, every day",
        )])),
    )
}

#[must_use]
pub fn monthly_budget_entry(
    budget: &SpendBudget,
    spent: &Money,
    projected: Option<Money>,
) -> LabeledValue {
    let limit = usd(Decimal::from(budget.monthly_limit_usd));
    let entry = LabeledValue::new("Monthly Budget", Quantity::spend(limit));
    let exceeds_limit = |cost: &Money| cost.amount() > limit.amount();
    if exceeds_limit(spent) || projected.as_ref().is_some_and(exceeds_limit) {
        entry.level(Severity::Warning)
    } else {
        entry
    }
}
