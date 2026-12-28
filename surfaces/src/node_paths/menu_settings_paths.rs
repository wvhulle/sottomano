use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, layer_appearance_indicators::LayerIndicatorKey,
        menu_behaviour_indicators::MenuBehaviourIndicatorKey,
    },
    menu_handles::menu_group_keys::MenuSettingsGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MenuSettingsIndicatorPath {
    Appearance(LayerIndicatorKey),
    Behaviour(MenuBehaviourIndicatorKey),
}

impl From<&MenuSettingsIndicatorPath> for MenuSettingsGroupKey {
    fn from(path: &MenuSettingsIndicatorPath) -> Self {
        match path {
            MenuSettingsIndicatorPath::Appearance(_) => MenuSettingsGroupKey::Appearance,
            MenuSettingsIndicatorPath::Behaviour(_) => MenuSettingsGroupKey::Behaviour,
        }
    }
}

impl<'path> From<&'path MenuSettingsIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path MenuSettingsIndicatorPath) -> Self {
        match path {
            MenuSettingsIndicatorPath::Appearance(child) => child,
            MenuSettingsIndicatorPath::Behaviour(child) => child,
        }
    }
}

impl From<PlacedChild<MenuSettingsGroupKey, LayerIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<MenuSettingsGroupKey, LayerIndicatorKey>) -> Self {
        IndicatorPath::MenuSettings(MenuSettingsIndicatorPath::Appearance(placed.child))
    }
}

impl From<PlacedChild<MenuSettingsGroupKey, MenuBehaviourIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<MenuSettingsGroupKey, MenuBehaviourIndicatorKey>) -> Self {
        IndicatorPath::MenuSettings(MenuSettingsIndicatorPath::Behaviour(placed.child))
    }
}
