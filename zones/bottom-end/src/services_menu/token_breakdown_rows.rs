use sottomano_surfaces::{
    hover_cards::value_cells::LabeledValue, localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::ai_usage_spend::token_quantities::token_breakdown::TokenBreakdown;

#[must_use]
pub fn token_breakdown_rows(tokens: TokenBreakdown) -> [LabeledValue; 5] {
    [
        LabeledValue::new("Tokens", Quantity::tokens(tokens.total_tokens())),
        LabeledValue::new("Input", Quantity::tokens(tokens.input_tokens)),
        LabeledValue::new("Output", Quantity::tokens(tokens.output_tokens)),
        LabeledValue::new("Cache Write", Quantity::tokens(tokens.cache_write_tokens)),
        LabeledValue::new("Cache Read", Quantity::tokens(tokens.cache_read_tokens)),
    ]
}
