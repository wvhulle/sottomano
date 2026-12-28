use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, menu_behaviour_indicators::MenuBehaviourIndicatorKey,
    },
    menu_handles::menu_group_keys::MenuSettingsGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MenuSettingsIndicatorPath {
    Behaviour(MenuBehaviourIndicatorKey),
}

impl From<&MenuSettingsIndicatorPath> for MenuSettingsGroupKey {
    fn from(path: &MenuSettingsIndicatorPath) -> Self {
        match path {
            MenuSettingsIndicatorPath::Behaviour(_) => MenuSettingsGroupKey::Behaviour,
        }
    }
}

impl<'path> From<&'path MenuSettingsIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path MenuSettingsIndicatorPath) -> Self {
        match path {
            MenuSettingsIndicatorPath::Behaviour(child) => child,
        }
    }
}

impl From<PlacedChild<MenuSettingsGroupKey, MenuBehaviourIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<MenuSettingsGroupKey, MenuBehaviourIndicatorKey>) -> Self {
        IndicatorPath::MenuSettings(MenuSettingsIndicatorPath::Behaviour(placed.child))
    }
}
