use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SystemdIndicatorKey {
    BootDuration,
    StartupUnits,
    SlowSystemJobs,
    SlowUserJobs,
    FailedSystemUnits,
    FailedUserUnits,
    LastShutdown,
}

impl SystemdIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            SystemdIndicatorKey::BootDuration => "Boot timeline",
            SystemdIndicatorKey::StartupUnits => "Startup units",
            SystemdIndicatorKey::SlowSystemJobs => "Slow system jobs",
            SystemdIndicatorKey::SlowUserJobs => "Slow user jobs",
            SystemdIndicatorKey::FailedSystemUnits => "Failed system units",
            SystemdIndicatorKey::FailedUserUnits => "Failed user units",
            SystemdIndicatorKey::LastShutdown => "Last shutdown",
        }
    }
}

impl Display for SystemdIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
