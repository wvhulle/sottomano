use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FocusIndicatorKey {
    CurrentFocus,
    Timeline,
    DailyBudget,
    ContextSwitches,
}

impl Display for FocusIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            FocusIndicatorKey::CurrentFocus => "Current focus",
            FocusIndicatorKey::Timeline => "Timeline",
            FocusIndicatorKey::DailyBudget => "Daily focus budget",
            FocusIndicatorKey::ContextSwitches => "Context switches",
        })
    }
}
