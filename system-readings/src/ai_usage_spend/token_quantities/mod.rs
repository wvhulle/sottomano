pub mod token_breakdown;
pub mod token_price;

use std::{iter::Sum, ops::Add, time::Duration};

use serde::Deserialize;
use uom::si::{
    f64::{Frequency, Ratio},
    frequency::{cycle_per_minute, hertz},
    ratio::ratio,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Deserialize)]
#[serde(transparent)]
pub struct TokenCount {
    pub token_total: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenRate {
    pub token_frequency: Frequency,
}

impl TokenRate {
    #[must_use]
    pub fn per_minute(tokens_per_minute: f64) -> Self {
        Self {
            token_frequency: Frequency::new::<cycle_per_minute>(tokens_per_minute),
        }
    }
}

impl TokenCount {
    #[must_use]
    pub fn checked_sub(self, earlier: Self) -> Option<Self> {
        self.token_total
            .checked_sub(earlier.token_total)
            .map(|token_total| Self { token_total })
    }

    #[must_use]
    pub fn per_second(self, elapsed: Duration) -> TokenRate {
        TokenRate {
            token_frequency: Frequency::new::<hertz>(
                self.token_total as f64 / elapsed.as_secs_f64(),
            ),
        }
    }

    #[must_use]
    pub fn filled_share(self, capacity: Self) -> Ratio {
        Ratio::new::<ratio>(self.token_total as f64 / capacity.token_total as f64)
    }
}

impl Add for TokenCount {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            token_total: self.token_total + other.token_total,
        }
    }
}

impl Sum for TokenCount {
    fn sum<Counts: Iterator<Item = Self>>(counts: Counts) -> Self {
        Self {
            token_total: counts.map(|count| count.token_total).sum(),
        }
    }
}

#[cfg(test)]
mod token_quantity_tests;
