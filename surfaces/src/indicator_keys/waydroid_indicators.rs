use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WaydroidKey {
    Container,
    Session,
}

impl WaydroidKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            WaydroidKey::Container => "Container",
            WaydroidKey::Session => "Session",
        }
    }
}

impl Display for WaydroidKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
