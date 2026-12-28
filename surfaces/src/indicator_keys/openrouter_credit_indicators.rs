use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum OpenRouterCreditKey {
    CreditSpend,
    StrictBudget,
    BestModels,
    MostUsedModel,
    MostUsedSpend,
}

impl OpenRouterCreditKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            OpenRouterCreditKey::CreditSpend => "OpenRouter soft budget",
            OpenRouterCreditKey::StrictBudget => "OpenRouter strict budget",
            OpenRouterCreditKey::BestModels => "Best models within price cap",
            OpenRouterCreditKey::MostUsedModel => "Most used model",
            OpenRouterCreditKey::MostUsedSpend => "Most used model spend",
        }
    }
}

impl Display for OpenRouterCreditKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
