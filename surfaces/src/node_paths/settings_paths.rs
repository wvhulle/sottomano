use serde::{Deserialize, Serialize};
use sottomano_shell_themes::shell_themes::ShellTheme;
use sottomano_toml_config::toast_sound_palette::SoundVariant;

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, launcher_setting_indicators::LauncherIndicatorKey,
        layer_appearance_indicators::LayerIndicatorKey,
        menu_bar_switch_indicators::MenuBarSwitchKey,
        menu_behaviour_indicators::MenuBehaviourIndicatorKey,
        notification_popup_indicators::NotificationPopupIndicatorKey,
        panels_indicators::PanelsIndicatorKey, screen_edge_indicators::ScreenEdgeIndicatorKey,
        sidebar_setting_indicators::SidebarIndicatorKey,
        window_list_setting_indicators::WindowListIndicatorKey,
        window_styling_indicators::WindowStylingIndicatorKey,
    },
    menu_handles::menu_group_keys::SettingsGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SettingsIndicatorPath {
    Theme(ShellTheme),
    Panels(PanelsIndicatorKey),
    SidebarSettings(SidebarIndicatorKey),
    Tooltips(LayerIndicatorKey),
    NotificationPopups(NotificationPopupIndicatorKey),
    ScreenEdge(ScreenEdgeIndicatorKey),
    Windows(WindowStylingIndicatorKey),
    WindowListSettings(WindowListIndicatorKey),
    LauncherSettings(LauncherIndicatorKey),
    UrgencySounds(SoundVariant),
    CategorySounds(SoundVariant),
    Menus(LayerIndicatorKey),
    MenuBehaviour(MenuBehaviourIndicatorKey),
    WindowMenuBarSwitch(MenuBarSwitchKey),
}

impl From<&SettingsIndicatorPath> for SettingsGroupKey {
    fn from(path: &SettingsIndicatorPath) -> Self {
        match path {
            SettingsIndicatorPath::Theme(_) => SettingsGroupKey::Theme,
            SettingsIndicatorPath::Panels(_) => SettingsGroupKey::Panels,
            SettingsIndicatorPath::SidebarSettings(_) => SettingsGroupKey::SidebarSettings,
            SettingsIndicatorPath::Tooltips(_) => SettingsGroupKey::Tooltips,
            SettingsIndicatorPath::NotificationPopups(_) => SettingsGroupKey::NotificationPopups,
            SettingsIndicatorPath::ScreenEdge(_) => SettingsGroupKey::ScreenEdge,
            SettingsIndicatorPath::Windows(_) => SettingsGroupKey::Windows,
            SettingsIndicatorPath::WindowListSettings(_) => SettingsGroupKey::WindowListSettings,
            SettingsIndicatorPath::LauncherSettings(_) => SettingsGroupKey::LauncherSettings,
            SettingsIndicatorPath::UrgencySounds(_) => SettingsGroupKey::UrgencySounds,
            SettingsIndicatorPath::CategorySounds(_) => SettingsGroupKey::CategorySounds,
            SettingsIndicatorPath::Menus(_) => SettingsGroupKey::Menus,
            SettingsIndicatorPath::MenuBehaviour(_) => SettingsGroupKey::MenuBehaviour,
            SettingsIndicatorPath::WindowMenuBarSwitch(_) => SettingsGroupKey::WindowMenuBarSwitch,
        }
    }
}

impl<'path> From<&'path SettingsIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path SettingsIndicatorPath) -> Self {
        match path {
            SettingsIndicatorPath::Theme(child) => child,
            SettingsIndicatorPath::Panels(child) => child,
            SettingsIndicatorPath::MenuBehaviour(child) => child,
            SettingsIndicatorPath::WindowMenuBarSwitch(child) => child,
            SettingsIndicatorPath::SidebarSettings(child) => child,
            SettingsIndicatorPath::Tooltips(child) | SettingsIndicatorPath::Menus(child) => child,
            SettingsIndicatorPath::NotificationPopups(child) => child,
            SettingsIndicatorPath::ScreenEdge(child) => child,
            SettingsIndicatorPath::Windows(child) => child,
            SettingsIndicatorPath::WindowListSettings(child) => child,
            SettingsIndicatorPath::LauncherSettings(child) => child,
            SettingsIndicatorPath::UrgencySounds(child)
            | SettingsIndicatorPath::CategorySounds(child) => child,
        }
    }
}

impl From<PlacedChild<SettingsGroupKey, ShellTheme>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, ShellTheme>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::Theme(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, PanelsIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, PanelsIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::Panels(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, SidebarIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, SidebarIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::SidebarSettings(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, LayerIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, LayerIndicatorKey>) -> Self {
        IndicatorPath::Settings(match placed.group {
            SettingsGroupKey::Tooltips => SettingsIndicatorPath::Tooltips(placed.child),
            SettingsGroupKey::Menus => SettingsIndicatorPath::Menus(placed.child),
            SettingsGroupKey::Theme
            | SettingsGroupKey::Panels
            | SettingsGroupKey::SidebarSettings
            | SettingsGroupKey::NotificationPopups
            | SettingsGroupKey::ScreenEdge
            | SettingsGroupKey::Windows
            | SettingsGroupKey::WindowListSettings
            | SettingsGroupKey::LauncherSettings
            | SettingsGroupKey::UrgencySounds
            | SettingsGroupKey::CategorySounds
            | SettingsGroupKey::MenuBehaviour
            | SettingsGroupKey::WindowMenuBarSwitch => {
                unreachable!("these indicators belong to another group")
            }
        })
    }
}

impl From<PlacedChild<SettingsGroupKey, NotificationPopupIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, NotificationPopupIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::NotificationPopups(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, ScreenEdgeIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, ScreenEdgeIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::ScreenEdge(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, WindowStylingIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, WindowStylingIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::Windows(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, WindowListIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, WindowListIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::WindowListSettings(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, LauncherIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, LauncherIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::LauncherSettings(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, SoundVariant>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, SoundVariant>) -> Self {
        IndicatorPath::Settings(match placed.group {
            SettingsGroupKey::UrgencySounds => SettingsIndicatorPath::UrgencySounds(placed.child),
            SettingsGroupKey::CategorySounds => SettingsIndicatorPath::CategorySounds(placed.child),
            SettingsGroupKey::Theme
            | SettingsGroupKey::Panels
            | SettingsGroupKey::SidebarSettings
            | SettingsGroupKey::Tooltips
            | SettingsGroupKey::NotificationPopups
            | SettingsGroupKey::ScreenEdge
            | SettingsGroupKey::Windows
            | SettingsGroupKey::WindowListSettings
            | SettingsGroupKey::LauncherSettings
            | SettingsGroupKey::Menus
            | SettingsGroupKey::MenuBehaviour
            | SettingsGroupKey::WindowMenuBarSwitch => {
                unreachable!("these indicators belong to another group")
            }
        })
    }
}

impl From<PlacedChild<SettingsGroupKey, MenuBehaviourIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, MenuBehaviourIndicatorKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::MenuBehaviour(placed.child))
    }
}

impl From<PlacedChild<SettingsGroupKey, MenuBarSwitchKey>> for IndicatorPath {
    fn from(placed: PlacedChild<SettingsGroupKey, MenuBarSwitchKey>) -> Self {
        IndicatorPath::Settings(SettingsIndicatorPath::WindowMenuBarSwitch(placed.child))
    }
}
