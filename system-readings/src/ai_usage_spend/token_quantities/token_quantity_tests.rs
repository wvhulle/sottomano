use std::time::Duration;

use rust_decimal::Decimal;
use uom::si::{frequency::hertz, ratio::percent};

use crate::ai_usage_spend::{
    spend_money::usd,
    token_quantities::{TokenCount, token_price::TokenPrice},
};

#[test]
fn million_tokens_at_three_microdollars_cost_three_dollars() {
    let price = TokenPrice {
        per_token: usd(Decimal::new(3, 6)),
    };
    assert_eq!(price * TokenCount::ONE_MILLION, usd(Decimal::from(3)));
}

#[test]
fn three_dollars_per_million_tokens_is_three_microdollars_per_token() {
    let price = TokenPrice::new(usd(Decimal::from(3)), TokenCount::ONE_MILLION);
    assert_eq!(price.per_token, usd(Decimal::new(3, 6)));
}

#[test]
fn quarter_filled_context_is_twenty_five_percent() {
    let fill = TokenCount { token_total: 1_024 }.filled_share(TokenCount { token_total: 4_096 });
    assert!((fill.get::<percent>() - 25.0).abs() < 1e-9);
}

#[test]
fn hundred_tokens_over_four_seconds_is_twenty_five_per_second() {
    let rate = TokenCount { token_total: 100 }.per_second(Duration::from_secs(4));
    assert!((rate.token_frequency.get::<hertz>() - 25.0).abs() < 1e-9);
}
