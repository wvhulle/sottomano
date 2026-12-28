use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LauncherIndicatorKey {
    HideOpenApps,
    SortByUsage,
}

impl LauncherIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            LauncherIndicatorKey::HideOpenApps => "Hide apps already open",
            LauncherIndicatorKey::SortByUsage => "Sort categories by usage",
        }
    }
}

impl Display for LauncherIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
