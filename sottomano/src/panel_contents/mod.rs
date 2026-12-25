pub(crate) mod group_subscriptions;
pub(crate) mod surface_appearance_settings;

use std::collections::HashSet;

use corredo::transitions::ExpansionState;
use iced::Task;
use sottomano_bottom_start_zone::settings_menu::menu_routing::SettingsMenuMessage;
use sottomano_compositor_model::compositor_window_state::CompositorWindowState;
use sottomano_panel_menus::panel_menus::{
    PanelMenus, menu_routing::PanelMenusMessage, window_menu_bar::WindowMenuBar,
};
use sottomano_panel_nodes::{
    app_launcher_menu::AppLauncherMenu, group_indicators::node_tree::NodeAction,
    group_menus::group_menu_state::NodeStates, panel_layout::GroupCollapsing,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    window_list::OutputWindows,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::{Config, SecretPaths};

use crate::shell_message::Message;

pub struct PanelContents {
    pub panel_menus: PanelMenus,
    pub group_menus: NodeStates,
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
            group_menus: NodeStates::default(),
            window_menu_bar: WindowMenuBar::default(),
            output_windows: OutputWindows::default(),
            app_launcher_menu: AppLauncherMenu::default(),
        }
    }

    pub fn load(&self, config: &Config, clock: Clock) -> Task<Message> {
        Task::batch([
            NodeStates::load().map(Message::NodeStates),
            AppLauncherMenu::load().map(Message::AppLauncher),
            OutputWindows::load().map(Message::WindowPreference),
            WindowMenuBar::load().map(Message::WindowMenuBar),
            self.panel_menus
                .load(config, clock)
                .map(Message::PanelMenus),
        ])
    }

    pub fn reheat_switch_heat(
        &mut self,
        config: &Config,
        compositor: &CompositorWindowState,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        let session_focus_group = &self.panel_menus.top_center.agenda.session_focus_group;
        self.panel_menus
            .bottom_start
            .settings
            .windows_group
            .reheat(
                config,
                self.panel_menus
                    .bottom_start
                    .settings
                    .screen_edge_group
                    .edge_shadow_look(
                        &config.theme.palette,
                        self.panel_menus
                            .bottom_start
                            .settings
                            .panels_group
                            .theme_contrast,
                    ),
                compositor,
                || session_focus_group.heat_level_borders(config),
                |window| session_focus_group.window_heat(window, config, clock),
            )
            .map(SettingsMenuMessage::Windows)
            .map(PanelMenusMessage::from)
    }

    pub fn collapse_when_auto_collapsing(&mut self) {
        if self
            .panel_menus
            .bottom_start
            .settings
            .panels_group
            .group_collapsing
            == GroupCollapsing::StayExpanded
        {
            return;
        }
        let expanded_before = self.group_menus.expansions.expanded.clone();
        self.group_menus.collapse_groups();
        self.close_collapsed_groups(&expanded_before);
    }

    pub(crate) fn close_collapsed_groups(
        &mut self,
        expanded_before: &HashSet<IndicatorGroupIdentity>,
    ) {
        let group_menus = &mut self.group_menus;
        expanded_before
            .iter()
            .filter(|group| {
                group_menus.expansions.group_expansion(group) == ExpansionState::Collapsed
            })
            .filter(|group| group.family == IndicatorGroupFamily::Menus)
            .for_each(|_group| group_menus.layer.close());
    }
}
