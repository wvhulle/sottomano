use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClaudeUsageKey {
    UsageWindows,
    EnterpriseSpend,
    CcusagePeriods,
    CcusageBlock,
    MostUsedModel,
    MostUsedSpend,
}

impl ClaudeUsageKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            ClaudeUsageKey::UsageWindows => "Subscription windows",
            ClaudeUsageKey::EnterpriseSpend => "Enterprise credit spend",
            ClaudeUsageKey::CcusagePeriods => "API-priced spend",
            ClaudeUsageKey::CcusageBlock => "5-hour block spend",
            ClaudeUsageKey::MostUsedModel => "Most used model",
            ClaudeUsageKey::MostUsedSpend => "Most used model spend",
        }
    }
}

impl Display for ClaudeUsageKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
