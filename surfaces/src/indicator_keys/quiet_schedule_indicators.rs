use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum QuietScheduleIndicatorKey {
    FollowSchedule,
    QuietFrom,
    QuietUntil,
    ScreenOff,
}

impl Display for QuietScheduleIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            QuietScheduleIndicatorKey::FollowSchedule => "Follow schedule",
            QuietScheduleIndicatorKey::QuietFrom => "Quiet from",
            QuietScheduleIndicatorKey::QuietUntil => "Quiet until",
            QuietScheduleIndicatorKey::ScreenOff => "Screen off while quiet",
        })
    }
}
