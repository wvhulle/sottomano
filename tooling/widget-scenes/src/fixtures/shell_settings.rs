use std::path::Path;

use sottomano_compositors::compositor_connection::CompositorKind;
use sottomano_menus::{
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::settings_menu::{
        compositor_styling_group::CompositorStylingGroup,
        notification_settings_group::NotificationSettingsGroup,
        panel_settings_group::PanelSettingsGroup, sidebar_settings_group::SidebarSettingsGroup,
    },
};
use sottomano_surfaces::{
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;

use crate::showcased_group::{ShowcasedGroup, showcased_shell_settings::ShowcasedShellSettings};

const UNREAD_CONFIG_HOME: &str = "showcase-never-reads-this";

pub fn surface_settings() -> ShowcasedGroup {
    ShowcasedGroup::ShellSettings(Box::new(ShowcasedShellSettings {
        panels: PanelSettingsGroup::default(),
        sidebar: SidebarSettingsGroup::default(),
        notifications: NotificationSettingsGroup::default(),
        menus: GroupMenuState::default(),
        compositor_styling: CompositorStylingGroup::new(CompositorRulesFile::in_config_home(
            Path::new(UNREAD_CONFIG_HOME),
            CompositorKind::COMPILED_IN.first().copied(),
        )),
        window_list: WindowList::default(),
        workspace_switcher: WorkspaceSwitcher::default(),
    }))
}
