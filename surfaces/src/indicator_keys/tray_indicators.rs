use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::desktop_windows_apps::status_notifier_tray::TrayItem;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TrayItemKey {
    pub item_name: String,
    pub address: String,
}

impl From<&TrayItem> for TrayItemKey {
    fn from(item: &TrayItem) -> Self {
        Self {
            item_name: item.name.clone(),
            address: item.address.clone(),
        }
    }
}

impl Display for TrayItemKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(&self.item_name)
    }
}
