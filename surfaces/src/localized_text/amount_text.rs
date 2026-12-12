use rust_decimal::Decimal;
use rusty_money::{Formatter, LocalFormat, Params, Position};
use sottomano_system_readings::ai_usage_spend::spend_money::Money;
use uom::si::{f64::Ratio, ratio::percent};

const SYMBOL_FIRST: &[Position] = &[Position::Sign, Position::Symbol, Position::Amount];
const SYMBOL_LAST: &[Position] = &[Position::Sign, Position::Amount, Position::Symbol];

#[must_use]
pub fn two_decimals(value: f64) -> String {
    format!("{}", (value * 100.0).round() / 100.0 + 0.0)
}

#[must_use]
pub fn percent_text(share: Ratio) -> String {
    format!("{}%", two_decimals(share.get::<percent>()))
}

#[must_use]
pub fn spend_text(money: &Money) -> String {
    let currency = money.currency();
    let amount = money.amount().normalize();
    let shown_digits = (currency.exponent..=Decimal::MAX_SCALE)
        .find(|digits| !amount.round_dp(*digits).is_zero())
        .filter(|first_significant| *first_significant > currency.exponent)
        .map_or(currency.exponent, |first_significant| first_significant + 1);
    let format = LocalFormat::from_locale(currency.locale);
    Formatter::money(
        &Money::from_decimal(amount, currency),
        Params {
            digit_separator: format.digit_separator,
            exponent_separator: format.exponent_separator,
            separator_pattern: format.digit_separator_pattern,
            positions: if currency.symbol_first {
                SYMBOL_FIRST
            } else {
                SYMBOL_LAST
            },
            rounding: Some(shown_digits),
            symbol: Some(currency.symbol),
            code: Some(currency.iso_alpha_code),
        },
    )
}

#[must_use]
pub fn compact_count_text(count: u64) -> String {
    match count {
        1_000_000_000.. => format!(
            "{}.{}B",
            count / 1_000_000_000,
            count % 1_000_000_000 / 100_000_000
        ),
        1_000_000.. => format!("{}.{}M", count / 1_000_000, count % 1_000_000 / 100_000),
        1_000.. => format!("{}.{}k", count / 1_000, count % 1_000 / 100),
        _ => count.to_string(),
    }
}
