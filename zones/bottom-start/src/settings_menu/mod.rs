use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::HoverCard;

pub mod launcher_settings_group;
pub mod menu_routing;
pub mod notification_popups_group;
pub mod notification_sounds_group;
pub mod panels_group;
pub mod screen_edge_group;
pub mod settings_group_header;
pub mod sidebar_settings_group;
pub mod theme_group;
pub mod tooltips_group;
pub mod window_list_settings_group;
pub mod windows_group;

use iced::Element;
use sottomano_panel_nodes::{
    app_launcher_menu::AppLauncherMenu,
    group_indicators::node_tree::{DrawPlacement, PanelNode},
};
use sottomano_shell_themes::theme_overrides::{LayerOverrides, ShellOverrides};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use self::{
    launcher_settings_group::LauncherSettingsGroup,
    menu_routing::SettingsMenuMessage,
    notification_popups_group::{
        NotificationPopupsFromParent, NotificationPopupsGroup, ToastArrangement,
    },
    notification_sounds_group::NotificationSoundsGroup,
    panels_group::PanelsGroup,
    screen_edge_group::ScreenEdgeGroup,
    sidebar_settings_group::SidebarSettingsGroup,
    theme_group::{ThemeGroup, ThemeGroupFromParent},
    tooltips_group::TooltipsGroup,
    window_list_settings_group::WindowListSettingsGroup,
    windows_group::WindowsGroup,
};

pub struct SettingsMenu {
    pub theme_group: ThemeGroup,
    pub panels_group: PanelsGroup,
    pub window_list_settings_group: WindowListSettingsGroup,
    pub sidebar_settings_group: SidebarSettingsGroup,
    pub notification_popups_group: NotificationPopupsGroup,
    pub urgency_sounds_group: NotificationSoundsGroup,
    pub category_sounds_group: NotificationSoundsGroup,
    pub tooltips_group: TooltipsGroup,
    pub windows_group: WindowsGroup,
    pub screen_edge_group: ScreenEdgeGroup,
    pub launcher_settings_group: LauncherSettingsGroup,
}

impl SettingsMenu {
    #[must_use]
    pub fn new(compositor_rules: CompositorRulesFile) -> Self {
        Self {
            theme_group: ThemeGroup::default(),
            panels_group: PanelsGroup::default(),
            window_list_settings_group: WindowListSettingsGroup::default(),
            sidebar_settings_group: SidebarSettingsGroup::default(),
            notification_popups_group: NotificationPopupsGroup::default(),
            urgency_sounds_group: NotificationSoundsGroup::urgency_chimes(),
            category_sounds_group: NotificationSoundsGroup::categories(),
            tooltips_group: TooltipsGroup::default(),
            windows_group: WindowsGroup::new(compositor_rules),
            screen_edge_group: ScreenEdgeGroup::default(),
            launcher_settings_group: LauncherSettingsGroup::default(),
        }
    }

    fn group_views<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: SettingsMenuFromParent<'node>,
        place: DrawPlacement,
    ) -> Vec<Element<'node, SettingsMenuMessage>> {
        vec![
            self.theme_group
                .view(config, clock, place, self.theme_input(&input), ())
                .map(SettingsMenuMessage::Theme),
            self.panels_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::Panels),
            self.sidebar_settings_group
                .view(config, clock, place, input.workspace_switcher, ())
                .map(SettingsMenuMessage::SidebarSettings),
            self.tooltips_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::Tooltips),
            self.notification_popups_group
                .view(
                    config,
                    clock,
                    place,
                    NotificationPopupsFromParent {
                        toast_arrangement: input.toast_arrangement,
                    },
                    (),
                )
                .map(SettingsMenuMessage::NotificationPopups),
            self.screen_edge_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::ScreenEdge),
            self.windows_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::Windows),
            self.window_list_settings_group
                .view(config, clock, place, input.window_list, ())
                .map(SettingsMenuMessage::WindowListSettings),
            self.launcher_settings_group
                .view(config, clock, place, input.app_launcher_menu, ())
                .map(SettingsMenuMessage::LauncherSettings),
            self.urgency_sounds_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::UrgencySounds),
            self.category_sounds_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::CategorySounds),
        ]
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        input: SettingsMenuFromParent<'_>,
    ) -> Option<HoverCard> {
        let row = &NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::Theme => {
                self.theme_group
                    .card(row, config, self.theme_input(&input), clock)
            }
            IndicatorGroupFamily::Panels => self.panels_group.card(row, config, clock),
            IndicatorGroupFamily::WindowListSettings => {
                self.window_list_settings_group
                    .card(row, config, input.window_list, clock)
            }
            IndicatorGroupFamily::SidebarSettings => {
                self.sidebar_settings_group
                    .card(row, config, input.workspace_switcher, clock)
            }
            IndicatorGroupFamily::NotificationPopups => {
                self.notification_popups_group
                    .card(row, config, input.toast_arrangement, clock)
            }
            IndicatorGroupFamily::UrgencySounds => {
                self.urgency_sounds_group.card(row, config, clock)
            }
            IndicatorGroupFamily::CategorySounds => {
                self.category_sounds_group.card(row, config, clock)
            }
            IndicatorGroupFamily::Tooltips => self.tooltips_group.card(config, clock, row),
            IndicatorGroupFamily::Windows => self.windows_group.card(config, clock, row),
            IndicatorGroupFamily::ScreenEdge => self.screen_edge_group.card(config, clock, row),
            IndicatorGroupFamily::LauncherSettings => {
                self.launcher_settings_group
                    .card(row, config, input.app_launcher_menu, clock)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct SettingsMenuFromParent<'parent> {
    pub scheme: ColorMode,
    pub menu_overrides: LayerOverrides,
    pub workspace_switcher: &'parent WorkspaceSwitcher,
    pub window_list: &'parent WindowList,
    pub toast_arrangement: ToastArrangement,
    pub app_launcher_menu: &'parent AppLauncherMenu,
}

impl SettingsMenu {
    pub(crate) fn theme_input(&self, input: &SettingsMenuFromParent<'_>) -> ThemeGroupFromParent {
        ThemeGroupFromParent {
            scheme: input.scheme,
            overrides: ShellOverrides {
                panels: self.panels_group.layer.overrides,
                panel_framing: self.panels_group.framing_overrides,
                sidebar: self.sidebar_settings_group.layer.overrides,
                notifications: self.notification_popups_group.layer.overrides,
                tooltips: self.tooltips_group.layer.overrides,
                menus: input.menu_overrides,
                screen_edge_shadow: self.screen_edge_group.overrides,
            },
        }
    }
}
