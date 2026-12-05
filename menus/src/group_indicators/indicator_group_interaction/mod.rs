use sottomano_surfaces::{
    indicator_group_identity::IndicatorGroupIdentity, window_list::OutputWindowsInteraction,
};
use strum::IntoStaticStr;

use crate::{
    group_indicators::indicator_group_content::IndicatorGroupExpansionMessage,
    group_menus::group_menu_state::GroupMenuMessage,
    panel_menus::{
        app_launcher_menu::AppLauncherMessage, menu_routing::PanelMenusInteraction,
        settings_menu::appearance_presets_group::AppearancePresetsMessage,
        window_menu_bar::WindowMenuBarInteraction,
    },
};

#[derive(Debug, Clone, IntoStaticStr)]
pub enum IndicatorGroupInteraction {
    PanelMenus(PanelMenusInteraction),
    AppearancePresets(AppearancePresetsMessage),
    WindowMenuBar(WindowMenuBarInteraction),
    OutputWindows(OutputWindowsInteraction),
    AppLauncher(AppLauncherMessage),
    GroupMenus(GroupMenuMessage),
}

impl IndicatorGroupInteraction {
    #[must_use]
    pub fn expand_group(group: IndicatorGroupIdentity) -> Self {
        IndicatorGroupInteraction::GroupMenus(GroupMenuMessage::Expansion {
            group,
            expansion: IndicatorGroupExpansionMessage::Expand,
        })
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
