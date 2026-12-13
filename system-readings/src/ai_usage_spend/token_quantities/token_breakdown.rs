use std::{iter::Sum, ops::Add};

use serde::Deserialize;

use crate::ai_usage_spend::token_quantities::TokenCount;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenBreakdown {
    pub input_tokens: TokenCount,
    pub output_tokens: TokenCount,
    #[serde(rename = "cacheCreationTokens", alias = "cacheCreationInputTokens")]
    pub cache_write_tokens: TokenCount,
    #[serde(rename = "cacheReadTokens", alias = "cacheReadInputTokens")]
    pub cache_read_tokens: TokenCount,
}

impl TokenBreakdown {
    #[must_use]
    pub fn total_tokens(self) -> TokenCount {
        self.input_tokens + self.output_tokens + self.cache_write_tokens + self.cache_read_tokens
    }
}

impl Add for TokenBreakdown {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            input_tokens: self.input_tokens + other.input_tokens,
            output_tokens: self.output_tokens + other.output_tokens,
            cache_write_tokens: self.cache_write_tokens + other.cache_write_tokens,
            cache_read_tokens: self.cache_read_tokens + other.cache_read_tokens,
        }
    }
}

impl Sum for TokenBreakdown {
    fn sum<Breakdowns: Iterator<Item = Self>>(breakdowns: Breakdowns) -> Self {
        breakdowns.fold(Self::default(), Add::add)
    }
}
