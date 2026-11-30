use strum::IntoStaticStr;

use crate::{
    group_menus::group_menu_state::GroupMenuMessage,
    panel_menus::{
        app_launcher_menu::AppLauncherMessage, menu_routing::PanelMenusInteraction,
        session_menu::tray_group::TrayMessage,
        settings_menu::appearance_presets_group::AppearancePresetsMessage,
        window_menu_bar::WindowMenuBarInteraction,
    },
    window_list::OutputWindowsInteraction,
};

#[derive(Debug, Clone, IntoStaticStr)]
pub enum IndicatorGroupInteraction {
    PanelMenus(PanelMenusInteraction),
    AppearancePresets(AppearancePresetsMessage),
    Tray(TrayMessage),
    WindowMenuBar(WindowMenuBarInteraction),
    OutputWindows(OutputWindowsInteraction),
    AppLauncher(AppLauncherMessage),
    GroupMenus(GroupMenuMessage),
}

impl From<TrayMessage> for IndicatorGroupInteraction {
    fn from(interaction: TrayMessage) -> Self {
        IndicatorGroupInteraction::Tray(interaction)
    }
}

impl From<WindowMenuBarInteraction> for IndicatorGroupInteraction {
    fn from(interaction: WindowMenuBarInteraction) -> Self {
        IndicatorGroupInteraction::WindowMenuBar(interaction)
    }
}

impl From<OutputWindowsInteraction> for IndicatorGroupInteraction {
    fn from(interaction: OutputWindowsInteraction) -> Self {
        IndicatorGroupInteraction::OutputWindows(interaction)
    }
}

impl From<AppLauncherMessage> for IndicatorGroupInteraction {
    fn from(interaction: AppLauncherMessage) -> Self {
        IndicatorGroupInteraction::AppLauncher(interaction)
    }
}

impl From<GroupMenuMessage> for IndicatorGroupInteraction {
    fn from(interaction: GroupMenuMessage) -> Self {
        IndicatorGroupInteraction::GroupMenus(interaction)
    }
}

impl From<AppearancePresetsMessage> for IndicatorGroupInteraction {
    fn from(interaction: AppearancePresetsMessage) -> Self {
        IndicatorGroupInteraction::AppearancePresets(interaction)
    }
}
