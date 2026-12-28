use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MenuBarSwitchKey {
    MenuBarUse,
    MenuBarLayout,
    LookupFailure,
}

impl MenuBarSwitchKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            MenuBarSwitchKey::MenuBarUse => "App menus in panel",
            MenuBarSwitchKey::MenuBarLayout => "One panel button per menu",
            MenuBarSwitchKey::LookupFailure => "Menu lookup",
        }
    }
}

impl Display for MenuBarSwitchKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
