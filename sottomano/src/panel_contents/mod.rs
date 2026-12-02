pub(crate) mod group_subscriptions;
pub(crate) mod surface_appearance_settings;

use iced::Task;
use sottomano_compositor_model::compositor_window_state::CompositorWindowState;
use sottomano_menus::{
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::{
        PanelMenus,
        app_launcher_menu::AppLauncherMenu,
        display_menu::color_temperature_group::ColorTemperatureGroup,
        menu_routing::PanelMenusMessage,
        settings_menu::{menu_routing::SettingsMenuMessage, panel_settings_group::GroupCollapsing},
        window_menu_bar::WindowMenuBar,
    },
};
use sottomano_surfaces::{background_runtime::clock::Clock, window_list::OutputWindows};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::{Config, SecretPaths};

use crate::shell_message::Message;

pub struct PanelContents {
    pub panel_menus: PanelMenus,
    pub group_menus: GroupMenuState,
    pub window_menu_bar: WindowMenuBar,
    pub output_windows: OutputWindows,
    pub app_launcher_menu: AppLauncherMenu,
}

impl PanelContents {
    pub fn new(
        config: &Config,
        secrets: SecretPaths,
        compositor_rules: CompositorRulesFile,
        clock: Clock,
    ) -> Self {
        Self {
            panel_menus: PanelMenus::new(config, secrets, compositor_rules, clock),
            group_menus: GroupMenuState::default(),
            window_menu_bar: WindowMenuBar::default(),
            output_windows: OutputWindows::default(),
            app_launcher_menu: AppLauncherMenu::default(),
        }
    }

    pub fn load(&self, clock: Clock) -> Task<Message> {
        Task::batch([
            GroupMenuState::load().map(Message::GroupMenuState),
            AppLauncherMenu::load().map(Message::AppLauncher),
            OutputWindows::load().map(Message::WindowPreference),
            WindowMenuBar::load().map(Message::WindowMenuBar),
            self.panel_menus.load(clock).map(Message::PanelMenus),
        ])
    }

    pub fn reheat_switch_heat(
        &mut self,
        config: &Config,
        compositor: &CompositorWindowState,
        clock: Clock,
    ) -> Task<Message> {
        let session_focus_group = &self.panel_menus.agenda.session_focus_group;
        self.panel_menus
            .settings
            .compositor_styling_group
            .reheat(
                config,
                self.panel_menus
                    .settings
                    .screen_edge_group
                    .edge_shadow_look(&config.theme.palette),
                || session_focus_group.heated_windows(compositor, config, clock),
            )
            .map(SettingsMenuMessage::CompositorStyling)
            .map(PanelMenusMessage::Settings)
            .map(Message::PanelMenus)
    }

    pub fn adopt_config(&mut self, previous: &Config, config: &Config) {
        let service = &config.launched_programs.color_temperature_service;
        if *service != previous.launched_programs.color_temperature_service {
            self.panel_menus.display.color_temperature_group =
                ColorTemperatureGroup::new(service.clone());
        }
    }

    pub fn collapse_when_auto_collapsing(&mut self) {
        if self
            .panel_menus
            .settings
            .panel_settings_group
            .group_collapsing
            == GroupCollapsing::StayExpanded
        {
            return;
        }
        self.panel_menus.collapse_groups();
        self.window_menu_bar.collapse();
        self.app_launcher_menu.collapse_settings();
        self.group_menus.collapse_settings();
    }
}
