use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WindowListIndicatorKey {
    RowLayout,
    TitleLength,
}

impl WindowListIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            WindowListIndicatorKey::RowLayout => "Group windows by directory",
            WindowListIndicatorKey::TitleLength => "Cap window titles",
        }
    }
}

impl Display for WindowListIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
