use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MessageBusKey {
    SessionBus,
    SystemBus,
    DaemonWarnings,
}

impl MessageBusKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            MessageBusKey::SessionBus => "Session bus",
            MessageBusKey::SystemBus => "System bus",
            MessageBusKey::DaemonWarnings => "Bus daemon warnings",
        }
    }
}

impl Display for MessageBusKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
