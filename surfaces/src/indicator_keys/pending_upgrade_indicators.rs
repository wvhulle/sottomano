use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PendingUpgradeKey {
    AvailableUpgrades,
    FirmwareUpgrades,
}

impl PendingUpgradeKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            PendingUpgradeKey::AvailableUpgrades => "Available upgrades",
            PendingUpgradeKey::FirmwareUpgrades => "Firmware upgrades",
        }
    }
}

impl Display for PendingUpgradeKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
