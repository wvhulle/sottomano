pub mod appearance_presets;
pub mod appearance_presets_group;
pub mod compositor_styling_group;
pub mod launcher_settings_group;
pub mod layer_appearance_controls;
pub mod menu_routing;
pub mod notification_settings_group;
pub mod panel_settings_group;
pub mod screen_edge_group;
pub mod sidebar_settings_group;
pub mod tooltip_settings_group;

use sottomano_surfaces::{
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::Config;

use self::{
    appearance_presets_group::AppearancePresetsGroup,
    compositor_styling_group::CompositorStylingGroup,
    launcher_settings_group::launcher_settings_group,
    notification_settings_group::{NotificationSettingsGroup, ToastArrangement},
    panel_settings_group::PanelSettingsGroup,
    screen_edge_group::ScreenEdgeGroup,
    sidebar_settings_group::SidebarSettingsGroup,
    tooltip_settings_group::TooltipSettingsGroup,
};
use crate::{
    group_indicators::indicator_group_content::IndicatorGroupContent,
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::{
        app_launcher_menu::AppLauncherMenu, settings_menu::appearance_presets::ShellAppearance,
        window_menu_bar::WindowMenuBar,
    },
};

pub struct SettingsMenu {
    pub appearance_presets_group: AppearancePresetsGroup,
    pub panel_settings_group: PanelSettingsGroup,
    pub sidebar_settings_group: SidebarSettingsGroup,
    pub notification_settings_group: NotificationSettingsGroup,
    pub tooltip_settings_group: TooltipSettingsGroup,
    pub compositor_styling_group: CompositorStylingGroup,
    pub screen_edge_group: ScreenEdgeGroup,
}

impl SettingsMenu {
    pub fn collapse(&mut self) {
        self.appearance_presets_group.collapse();
        self.panel_settings_group.collapse();
        self.sidebar_settings_group.collapse();
        self.notification_settings_group.collapse();
        self.tooltip_settings_group.collapse();
        self.compositor_styling_group.collapse();
        self.screen_edge_group.collapse();
    }

    #[must_use]
    pub fn new(compositor_rules: CompositorRulesFile) -> Self {
        Self {
            appearance_presets_group: AppearancePresetsGroup::default(),
            panel_settings_group: PanelSettingsGroup::default(),
            sidebar_settings_group: SidebarSettingsGroup::default(),
            notification_settings_group: NotificationSettingsGroup::default(),
            tooltip_settings_group: TooltipSettingsGroup::default(),
            compositor_styling_group: CompositorStylingGroup::new(compositor_rules),
            screen_edge_group: ScreenEdgeGroup::default(),
        }
    }

    #[must_use]
    pub fn surface_settings_contents<'view>(
        &'view self,
        config: &'view Config,
        shell_appearance: ShellAppearance,
        workspace_switcher: &'view WorkspaceSwitcher,
        window_list: &'view WindowList,
        toast_arrangement: ToastArrangement,
    ) -> Vec<IndicatorGroupContent<'view>> {
        vec![
            self.appearance_presets_group
                .group_content(shell_appearance),
            self.panel_settings_group.group_content(config, window_list),
            self.sidebar_settings_group
                .group_content(config, workspace_switcher),
            self.notification_settings_group
                .group_content(config, toast_arrangement),
        ]
    }

    #[must_use]
    pub fn menu_settings_contents<'view>(
        &'view self,
        config: &'view Config,
        group_menus: &'view GroupMenuState,
        window_menu_bar: &'view WindowMenuBar,
        app_launcher_menu: &'view AppLauncherMenu,
    ) -> Vec<IndicatorGroupContent<'view>> {
        vec![
            self.compositor_styling_group.group_content(config),
            self.screen_edge_group.group_content(config),
            group_menus.settings_content(config),
            self.tooltip_settings_group.group_content(config),
            window_menu_bar.switch_content(),
            launcher_settings_group(app_launcher_menu),
        ]
    }
}
