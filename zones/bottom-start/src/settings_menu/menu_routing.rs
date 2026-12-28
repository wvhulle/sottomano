use iced::Task;
use sottomano_panel_nodes::group_indicators::node_tree::{
    Liveness, MenuNode, NodeAction, NodeStateMessage, change_groups, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::menu_group_keys::SettingsGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    SettingsInput, SettingsMenu, SettingsParentState,
    launcher_settings_group::{LauncherSettingsMessage, launcher_options::LauncherOptions},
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

    const fn input<'menu>(
        &'menu self,
        parent_state: SettingsParentState<'menu>,
        config: &'menu Config,
    ) -> SettingsInput<'menu> {
        SettingsInput {
            shell_settings: &self.shell_settings,
            parent_state,
            config,
        }
    }

    fn close_hidden_sliders(&mut self, group: SettingsGroupKey) {
        if self[group].menu_reading_liveness() != Liveness::Open {
            self.shell_settings.close_sliders(group);
        }
    }
}

impl MenuNode for SettingsMenu {
    type Zone = BottomStartZone;

    fn child_input<'node>(
        &'node self,
        parent_state: BottomStartParentState<'node>,
        config: &'node Config,
    ) -> Self::ChildInput<'node> {
        self.input(parent_state.settings, config)
    }

    fn update(
        &mut self,
        message: SettingsMenuMessage,
        parent_state: BottomStartParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<SettingsMenuMessage> {
        let parent_state = parent_state.settings;

        let input = SettingsInput {
            shell_settings: &self.shell_settings,
            parent_state,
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
            SettingsMenuMessage::Shared(shared) => {
                let changed = change_groups(&mut self.groups, |key, group| {
                    group.state_changed(key, shared.clone(), input, config, clock)
                });
                let group_keys: Vec<_> = self.child_keys().collect();
                group_keys
                    .into_iter()
                    .for_each(|group| self.close_hidden_sliders(group));
                return changed;
            }
        };
        let grouped = match self.groups.get_mut(&key) {
            Some(group) => group.update(key, message.clone(), input, config, clock),
            None => NodeAction::None,
        };
        if let SettingsMenuMessage::Panels(PanelsMessage::State(_))
        | SettingsMenuMessage::SidebarSettings(SidebarSettingsMessage::State(_))
        | SettingsMenuMessage::NotificationPopups(NotificationPopupsMessage::State(_))
        | SettingsMenuMessage::Tooltips(TooltipsMessage::State(_))
        | SettingsMenuMessage::Windows(WindowsMessage::State(_))
        | SettingsMenuMessage::ScreenEdge(ScreenEdgeMessage::State(_)) = &message
        {
            self.close_hidden_sliders(key);
        }
        NodeAction::Batch(vec![grouped, self.shell_settings.update(message)])
    }
}
