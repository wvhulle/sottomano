use std::time::Duration;

use rust_decimal::Decimal;
use uom::si::{frequency::hertz, ratio::percent};

use crate::ai_usage_spend::{
    spend_money::usd,
    token_quantities::{
        TokenCount, TokenRate, token_breakdown::TokenBreakdown, token_price::TokenPrice,
    },
};

#[test]
fn three_dollars_per_million_tokens_is_three_microdollars_per_token() {
    let price = TokenPrice::quoted_per_million_tokens(usd(Decimal::from(3)));
    assert_eq!(price.per_token, usd(Decimal::new(3, 6)));
    assert_eq!(price.per_million_tokens(), usd(Decimal::from(3)));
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

#[test]
fn breakdowns_sum_field_wise_and_total_all_kinds() {
    let breakdown = TokenBreakdown {
        input_tokens: TokenCount { token_total: 1 },
        output_tokens: TokenCount { token_total: 2 },
        cache_write_tokens: TokenCount { token_total: 3 },
        cache_read_tokens: TokenCount { token_total: 4 },
    };
    let summed: TokenBreakdown = [breakdown, breakdown].into_iter().sum();
    assert_eq!(summed.cache_read_tokens, TokenCount { token_total: 8 });
    assert_eq!(summed.total_tokens(), TokenCount { token_total: 20 });
}

#[test]
fn six_hundred_tokens_per_minute_is_ten_per_second() {
    let rate = TokenRate::per_minute(600.0);
    assert!((rate.token_frequency.get::<hertz>() - 10.0).abs() < 1e-9);
}
