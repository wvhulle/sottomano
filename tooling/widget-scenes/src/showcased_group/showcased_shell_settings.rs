use sottomano_menus::{
    group_indicators::indicator_group_content::IndicatorGroupContent,
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::settings_menu::{
        compositor_styling_group::CompositorStylingGroup,
        notification_settings_group::NotificationSettingsGroup,
        panel_settings_group::PanelSettingsGroup, sidebar_settings_group::SidebarSettingsGroup,
    },
};
use sottomano_surfaces::{
    notification_toasts::NotificationSettings, window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_toml_config::Config;

pub struct ShowcasedShellSettings {
    pub panels: PanelSettingsGroup,
    pub sidebar: SidebarSettingsGroup,
    pub notifications: NotificationSettingsGroup,
    pub menus: GroupMenuState,
    pub compositor_styling: CompositorStylingGroup,
}

impl ShowcasedShellSettings {
    pub(super) fn group_contents<'view>(
        &'view self,
        config: &'view Config,
    ) -> Vec<IndicatorGroupContent<'view>> {
        vec![
            self.panels.group_content(config, &WindowList::default()),
            self.sidebar
                .group_content(config, &WorkspaceSwitcher::default()),
            self.notifications
                .group_content(config, NotificationSettings::default().toast_arrangement),
            self.compositor_styling.group_content(config),
            self.menus.settings_content(config),
        ]
    }
}
