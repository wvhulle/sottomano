use std::ops::Mul;

use rust_decimal::Decimal;

use crate::ai_usage_spend::{spend_money::Money, token_quantities::TokenCount};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenPrice {
    pub per_token: Money,
}

impl TokenPrice {
    #[must_use]
    pub fn new(cost: Money, tokens: TokenCount) -> Self {
        Self {
            per_token: Money::from_decimal(cost.amount() / token_amount(tokens), cost.currency()),
        }
    }
}

fn token_amount(tokens: TokenCount) -> Decimal {
    Decimal::from(tokens.token_total)
}

impl Mul<TokenCount> for TokenPrice {
    type Output = Money;

    fn mul(self, tokens: TokenCount) -> Money {
        Money::from_decimal(
            self.per_token.amount() * token_amount(tokens),
            self.per_token.currency(),
        )
    }
}
