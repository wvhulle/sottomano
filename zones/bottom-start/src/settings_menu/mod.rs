use sottomano_surfaces::hover_cards::hover_card_body::shown_hover_card::HoverCard;

pub mod appearance_presets_group;
pub mod compositor_styling_group;
pub mod launcher_settings_group;
pub mod menu_routing;
pub mod notification_settings_group;
pub mod notification_sounds_group;
pub mod panel_settings_group;
pub mod screen_edge_group;
pub mod settings_group_header;
pub mod sidebar_settings_group;
pub mod tooltip_settings_group;
pub mod window_list_settings_group;

use iced::Element;
use sottomano_panel_nodes::{
    app_launcher_menu::AppLauncherMenu,
    appearance_presets::ShellAppearance,
    group_indicators::node_tree::{DrawPlacement, PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_toml_config::Config;

use self::{
    appearance_presets_group::{AppearancePresetsFromParent, AppearancePresetsGroup},
    compositor_styling_group::CompositorStylingGroup,
    launcher_settings_group::LauncherSettingsGroup,
    menu_routing::SettingsMenuMessage,
    notification_settings_group::{
        NotificationSettingsFromParent, NotificationSettingsGroup, ToastArrangement,
    },
    notification_sounds_group::NotificationSoundsGroup,
    panel_settings_group::PanelSettingsGroup,
    screen_edge_group::ScreenEdgeGroup,
    sidebar_settings_group::SidebarSettingsGroup,
    tooltip_settings_group::TooltipSettingsGroup,
    window_list_settings_group::WindowListSettingsGroup,
};

pub struct SettingsMenu {
    pub appearance_presets_group: AppearancePresetsGroup,
    pub panel_settings_group: PanelSettingsGroup,
    pub window_list_settings_group: WindowListSettingsGroup,
    pub sidebar_settings_group: SidebarSettingsGroup,
    pub notification_settings_group: NotificationSettingsGroup,
    pub urgency_sounds_group: NotificationSoundsGroup,
    pub category_sounds_group: NotificationSoundsGroup,
    pub tooltip_settings_group: TooltipSettingsGroup,
    pub compositor_styling_group: CompositorStylingGroup,
    pub screen_edge_group: ScreenEdgeGroup,
    pub launcher_settings_group: LauncherSettingsGroup,
}

impl SettingsMenu {
    #[must_use]
    pub fn new(compositor_rules: CompositorRulesFile) -> Self {
        Self {
            appearance_presets_group: AppearancePresetsGroup::default(),
            panel_settings_group: PanelSettingsGroup::default(),
            window_list_settings_group: WindowListSettingsGroup::default(),
            sidebar_settings_group: SidebarSettingsGroup::default(),
            notification_settings_group: NotificationSettingsGroup::default(),
            urgency_sounds_group: NotificationSoundsGroup::urgency_chimes(),
            category_sounds_group: NotificationSoundsGroup::categories(),
            tooltip_settings_group: TooltipSettingsGroup::default(),
            compositor_styling_group: CompositorStylingGroup::new(compositor_rules),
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
            self.appearance_presets_group
                .view(
                    config,
                    clock,
                    place,
                    AppearancePresetsFromParent {
                        current: input.shell_appearance,
                    },
                    (),
                )
                .map(SettingsMenuMessage::AppearancePresets),
            self.panel_settings_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::PanelSettings),
            self.window_list_settings_group
                .view(config, clock, place, input.window_list, ())
                .map(SettingsMenuMessage::WindowListSettings),
            self.sidebar_settings_group
                .view(config, clock, place, input.workspace_switcher, ())
                .map(SettingsMenuMessage::SidebarSettings),
            self.notification_settings_group
                .view(
                    config,
                    clock,
                    place,
                    NotificationSettingsFromParent {
                        toast_arrangement: input.toast_arrangement,
                    },
                    (),
                )
                .map(SettingsMenuMessage::NotificationSettings),
            self.urgency_sounds_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::UrgencySounds),
            self.category_sounds_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::CategorySounds),
            self.compositor_styling_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::CompositorStyling),
            self.screen_edge_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::ScreenEdge),
            self.tooltip_settings_group
                .view(config, clock, place, (), ())
                .map(SettingsMenuMessage::TooltipSettings),
            self.launcher_settings_group
                .view(config, clock, place, input.app_launcher_menu, ())
                .map(SettingsMenuMessage::LauncherSettings),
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
            IndicatorGroupFamily::AppearancePresets => {
                self.appearance_presets_group
                    .card(row, config, input.shell_appearance, clock)
            }
            IndicatorGroupFamily::PanelSettings => {
                self.panel_settings_group.card(row, config, clock)
            }
            IndicatorGroupFamily::WindowListSettings => {
                self.window_list_settings_group
                    .card(row, config, input.window_list, clock)
            }
            IndicatorGroupFamily::SidebarSettings => {
                self.sidebar_settings_group
                    .card(row, config, input.workspace_switcher, clock)
            }
            IndicatorGroupFamily::NotificationSettings => {
                self.notification_settings_group
                    .card(row, config, input.toast_arrangement, clock)
            }
            IndicatorGroupFamily::UrgencySounds => {
                self.urgency_sounds_group.card(row, config, clock)
            }
            IndicatorGroupFamily::CategorySounds => {
                self.category_sounds_group.card(row, config, clock)
            }
            IndicatorGroupFamily::TooltipSettings => {
                self.tooltip_settings_group.card(config, clock, row)
            }
            IndicatorGroupFamily::CompositorStyling => {
                self.compositor_styling_group.card(config, clock, row)
            }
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
    pub shell_appearance: ShellAppearance,
    pub workspace_switcher: &'parent WorkspaceSwitcher,
    pub window_list: &'parent WindowList,
    pub toast_arrangement: ToastArrangement,
    pub app_launcher_menu: &'parent AppLauncherMenu,
}
