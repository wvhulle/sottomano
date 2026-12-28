use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{child_identity::ChildIdentity, menu_bar_switch_indicators::MenuBarSwitchKey},
    menu_handles::menu_group_keys::WindowMenuBarGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WindowMenuBarIndicatorPath {
    Switch(MenuBarSwitchKey),
}

impl From<&WindowMenuBarIndicatorPath> for WindowMenuBarGroupKey {
    fn from(path: &WindowMenuBarIndicatorPath) -> Self {
        match path {
            WindowMenuBarIndicatorPath::Switch(_) => WindowMenuBarGroupKey::Switch,
        }
    }
}

impl<'path> From<&'path WindowMenuBarIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path WindowMenuBarIndicatorPath) -> Self {
        match path {
            WindowMenuBarIndicatorPath::Switch(child) => child,
        }
    }
}

impl From<PlacedChild<WindowMenuBarGroupKey, MenuBarSwitchKey>> for IndicatorPath {
    fn from(placed: PlacedChild<WindowMenuBarGroupKey, MenuBarSwitchKey>) -> Self {
        IndicatorPath::WindowMenuBar(WindowMenuBarIndicatorPath::Switch(placed.child))
    }
}
