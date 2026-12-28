use iced::Task;
use sottomano_panel_nodes::group_indicators::node_tree::{
    MenuNode, NodeAction, NodeStateMessage, share_state_change,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    SettingsInput, SettingsMenu,
    launcher_settings_group::{LauncherSettingsMessage, launcher_options::LauncherOptions},
    menu_appearance_group::MenuAppearanceMessage,
    menu_bar_switch_group::WindowMenuBarSwitchMessage,
    menu_behaviour_group::MenuBehaviourMessage,
    notification_popups_group::NotificationPopupsMessage,
    notification_sounds_group::NotificationSoundsMessage,
    panels_group::{PanelsMessage, panel_settings::PanelSettings},
    screen_edge_group::{ScreenEdgeMessage, screen_edge_settings::ScreenEdgeSettings},
    sidebar_settings_group::SidebarSettingsMessage,
    theme_group::{ThemeGroup, ThemeGroupMessage},
    tooltips_group::TooltipsMessage,
    window_list_settings_group::WindowListSettingsMessage,
    windows_group::{WindowsMessage, window_styling_controls::WindowStylingControls},
};
use crate::{BottomStartParentState, BottomStartZone};

#[derive(Debug, Clone)]
pub enum SettingsMenuMessage {
    Theme(ThemeGroupMessage),
    Panels(PanelsMessage),
    WindowListSettings(WindowListSettingsMessage),
    SidebarSettings(SidebarSettingsMessage),
    NotificationPopups(NotificationPopupsMessage),
    UrgencySounds(NotificationSoundsMessage),
    CategorySounds(NotificationSoundsMessage),
    Tooltips(TooltipsMessage),
    Windows(WindowsMessage),
    ScreenEdge(ScreenEdgeMessage),
    LauncherSettings(LauncherSettingsMessage),
    Menus(MenuAppearanceMessage),
    MenuBehaviour(MenuBehaviourMessage),
    WindowMenuBarSwitch(WindowMenuBarSwitchMessage),
    Shared(NodeStateMessage),
}

impl SettingsMenu {
    pub fn load() -> Task<SettingsMenuMessage> {
        Task::batch([
            ThemeGroup::load().map(SettingsMenuMessage::Theme),
            ScreenEdgeSettings::load().map(SettingsMenuMessage::ScreenEdge),
            PanelSettings::load().map(SettingsMenuMessage::Panels),
            WindowStylingControls::load().map(SettingsMenuMessage::Windows),
            LauncherOptions::load().map(SettingsMenuMessage::LauncherSettings),
        ])
    }
}

impl MenuNode for SettingsMenu {
    type Zone = BottomStartZone;

    fn child_input<'node>(
        &'node self,
        parent_state: BottomStartParentState<'node>,
        config: &'node Config,
    ) -> Self::ChildInput<'node> {
        SettingsInput {
            parent_state: parent_state.settings,
            config,
        }
    }

    fn update(
        &mut self,
        message: SettingsMenuMessage,
        parent_state: BottomStartParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SettingsMenuMessage> {
        let input = SettingsInput {
            parent_state: parent_state.settings,
            config,
        };
        let key = match &message {
            SettingsMenuMessage::Theme(_) => SettingsGroupKey::Theme,
            SettingsMenuMessage::Panels(_) => SettingsGroupKey::Panels,
            SettingsMenuMessage::WindowListSettings(_) => SettingsGroupKey::WindowListSettings,
            SettingsMenuMessage::SidebarSettings(_) => SettingsGroupKey::SidebarSettings,
            SettingsMenuMessage::NotificationPopups(_) => SettingsGroupKey::NotificationPopups,
            SettingsMenuMessage::UrgencySounds(_) => SettingsGroupKey::UrgencySounds,
            SettingsMenuMessage::CategorySounds(_) => SettingsGroupKey::CategorySounds,
            SettingsMenuMessage::Tooltips(_) => SettingsGroupKey::Tooltips,
            SettingsMenuMessage::Windows(_) => SettingsGroupKey::Windows,
            SettingsMenuMessage::ScreenEdge(_) => SettingsGroupKey::ScreenEdge,
            SettingsMenuMessage::LauncherSettings(_) => SettingsGroupKey::LauncherSettings,
            SettingsMenuMessage::Menus(_) => SettingsGroupKey::Menus,
            SettingsMenuMessage::MenuBehaviour(_) => SettingsGroupKey::MenuBehaviour,
            SettingsMenuMessage::WindowMenuBarSwitch(_) => SettingsGroupKey::WindowMenuBarSwitch,
            SettingsMenuMessage::Shared(shared) => {
                return share_state_change(&mut self.groups, shared, input, config, clock);
            }
        };
        match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message, input, config, clock),
            None => NodeAction::None,
        }
    }
}
