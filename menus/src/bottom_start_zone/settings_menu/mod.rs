use sottomano_surfaces::hover_cards::hover_card_body::hover_card_source_delivery::HoverCard;

use crate::group_indicators::node_tree::PlacedReading;
pub mod appearance_presets;
pub mod appearance_presets_group;
pub mod compositor_styling_group;
pub mod launcher_settings_group;
pub mod layer_appearance_controls;
pub mod menu_routing;
pub mod notification_settings_group;
pub mod panel_settings_group;
pub mod screen_edge_group;
pub mod setting_slider_row;
pub mod setting_switch_row;
pub mod settings_group_header;
pub mod sidebar_settings_group;
pub mod tooltip_settings_group;
pub mod window_list_settings_group;

use iced::Element;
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
    appearance_presets::ShellAppearance,
    appearance_presets_group::{AppearancePresetsGroup, AppearancePresetsInput},
    compositor_styling_group::CompositorStylingGroup,
    launcher_settings_group::LauncherSettingsGroup,
    menu_routing::SettingsMenuMessage,
    notification_settings_group::{
        NotificationSettingsGroup, NotificationSettingsInput, ToastArrangement,
    },
    panel_settings_group::PanelSettingsGroup,
    screen_edge_group::ScreenEdgeGroup,
    sidebar_settings_group::SidebarSettingsGroup,
    tooltip_settings_group::TooltipSettingsGroup,
    window_list_settings_group::WindowListSettingsGroup,
};
use crate::{
    group_indicators::node_tree::{NodePlace, PanelNode},
    panel_menus::app_launcher_menu::AppLauncherMenu,
};

pub struct SettingsMenu {
    pub appearance_presets_group: AppearancePresetsGroup,
    pub panel_settings_group: PanelSettingsGroup,
    pub window_list_settings_group: WindowListSettingsGroup,
    pub sidebar_settings_group: SidebarSettingsGroup,
    pub notification_settings_group: NotificationSettingsGroup,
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
        input: SettingsMenuInput<'node>,
        place: NodePlace,
    ) -> Vec<Element<'node, SettingsMenuMessage>> {
        vec![
            self.appearance_presets_group
                .view(
                    config,
                    clock,
                    AppearancePresetsInput {
                        current: input.shell_appearance,
                        place,
                    },
                )
                .map(SettingsMenuMessage::AppearancePresets),
            self.panel_settings_group
                .view(config, clock, place)
                .map(SettingsMenuMessage::PanelSettings),
            self.window_list_settings_group
                .view(
                    config,
                    clock,
                    PlacedReading {
                        reading: input.window_list,
                        place,
                    },
                )
                .map(SettingsMenuMessage::WindowListSettings),
            self.sidebar_settings_group
                .view(
                    config,
                    clock,
                    PlacedReading {
                        reading: input.workspace_switcher,
                        place,
                    },
                )
                .map(SettingsMenuMessage::SidebarSettings),
            self.notification_settings_group
                .view(
                    config,
                    clock,
                    NotificationSettingsInput {
                        toast_arrangement: input.toast_arrangement,
                        place,
                    },
                )
                .map(SettingsMenuMessage::NotificationSettings),
            self.compositor_styling_group
                .view(config, clock, place)
                .map(SettingsMenuMessage::CompositorStyling),
            self.screen_edge_group
                .view(config, clock, place)
                .map(SettingsMenuMessage::ScreenEdge),
            self.tooltip_settings_group
                .view(config, clock, place)
                .map(SettingsMenuMessage::TooltipSettings),
            self.launcher_settings_group
                .view(
                    config,
                    clock,
                    PlacedReading {
                        reading: input.app_launcher_menu,
                        place,
                    },
                )
                .map(SettingsMenuMessage::LauncherSettings),
        ]
    }

    #[must_use]
    pub fn card(
        &self,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
        input: SettingsMenuInput<'_>,
    ) -> Option<HoverCard> {
        let row = &NodeName::Named(key.name.clone());
        match key.group.family {
            IndicatorGroupFamily::AppearancePresets => {
                self.appearance_presets_group
                    .card(row, config, input.shell_appearance, clock)
            }
            IndicatorGroupFamily::PanelSettings => self.panel_settings_group.card(row, config, clock),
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
pub struct SettingsMenuInput<'input> {
    pub place: NodePlace,
    pub shell_appearance: ShellAppearance,
    pub workspace_switcher: &'input WorkspaceSwitcher,
    pub window_list: &'input WindowList,
    pub toast_arrangement: ToastArrangement,
    pub app_launcher_menu: &'input AppLauncherMenu,
}
