use rust_decimal::Decimal;

use crate::ai_usage_spend::spend_money::Money;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TokenPrice {
    pub per_token: Money,
}

impl TokenPrice {
    #[must_use]
    pub fn quoted_per_million_tokens(per_million_tokens: Money) -> Self {
        Self {
            per_token: Money::from_decimal(
                per_million_tokens.amount() / Decimal::from(1_000_000),
                per_million_tokens.currency(),
            ),
        }
    }

    #[must_use]
    pub fn per_million_tokens(self) -> Money {
        Money::from_decimal(
            self.per_token.amount() * Decimal::from(1_000_000),
            self.per_token.currency(),
        )
    }
}
