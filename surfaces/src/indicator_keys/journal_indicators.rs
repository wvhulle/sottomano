use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum JournalIndicatorKey {
    KernelLog,
    ServiceErrors,
    Coredumps,
    OomKills,
}

impl Display for JournalIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            JournalIndicatorKey::KernelLog => "Kernel log",
            JournalIndicatorKey::ServiceErrors => "Service errors",
            JournalIndicatorKey::Coredumps => "Coredumps",
            JournalIndicatorKey::OomKills => "OOM kills",
        })
    }
}
