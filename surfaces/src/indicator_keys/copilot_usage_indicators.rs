use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CopilotUsageKey {
    MeteredQuota,
    FreeQuota,
    CliSpend,
    MostUsedModel,
    MostUsedSpend,
}

impl CopilotUsageKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            CopilotUsageKey::MeteredQuota => "Copilot quota",
            CopilotUsageKey::FreeQuota => "Copilot free quota",
            CopilotUsageKey::CliSpend => "Copilot CLI spend",
            CopilotUsageKey::MostUsedModel => "Most used model",
            CopilotUsageKey::MostUsedSpend => "Most used model spend",
        }
    }
}

impl Display for CopilotUsageKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
