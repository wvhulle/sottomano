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

use self::{
    appearance_presets_group::{AppearancePresetsGroup, AppearancePresetsPanel},
    compositor_styling_group::{
        CompositorStylingGroup, styling_group_indicators::CompositorStylingPanel,
    },
    launcher_settings_group::LauncherSettingsPanel,
    notification_settings_group::{
        NotificationSettingsGroup, NotificationSettingsPanel, ToastArrangement,
    },
    panel_settings_group::{PanelSettingsGroup, PanelSettingsPanel},
    screen_edge_group::{ScreenEdgeGroup, ScreenEdgePanel},
    sidebar_settings_group::{SidebarSettingsGroup, SidebarSettingsPanel},
    tooltip_settings_group::{TooltipSettingsGroup, TooltipSettingsPanel},
};
use crate::{
    group_indicators::panel_node::{ErasedGroup, ErasedNode},
    group_menus::{group_menu_settings::GroupMenuSettingsPanel, group_menu_state::NodeStates},
    panel_menus::{
        app_launcher_menu::AppLauncherMenu,
        settings_menu::appearance_presets::ShellAppearance,
        window_menu_bar::{WindowMenuBar, menu_bar_switch::WindowMenuBarSwitch},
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
    pub fn surface_settings_nodes<'model>(
        &'model self,
        shell_appearance: ShellAppearance,
        workspace_switcher: &'model WorkspaceSwitcher,
        window_list: &'model WindowList,
        toast_arrangement: ToastArrangement,
    ) -> Vec<ErasedNode<'model>> {
        vec![
            ErasedGroup(AppearancePresetsPanel {
                current: shell_appearance,
            })
            .into(),
            ErasedGroup(PanelSettingsPanel {
                panel_settings: &self.panel_settings_group,
                window_list,
            })
            .into(),
            ErasedGroup(SidebarSettingsPanel {
                sidebar_settings: &self.sidebar_settings_group,
                workspace_switcher,
            })
            .into(),
            ErasedGroup(NotificationSettingsPanel {
                notification_settings: &self.notification_settings_group,
                toast_arrangement,
            })
            .into(),
        ]
    }

    #[must_use]
    pub fn menu_settings_nodes<'model>(
        &'model self,
        group_menus: &'model NodeStates,
        window_menu_bar: &'model WindowMenuBar,
        app_launcher_menu: &'model AppLauncherMenu,
    ) -> Vec<ErasedNode<'model>> {
        vec![
            ErasedGroup(CompositorStylingPanel {
                styling: &self.compositor_styling_group,
            })
            .into(),
            ErasedGroup(ScreenEdgePanel {
                screen_edge: &self.screen_edge_group,
            })
            .into(),
            ErasedGroup(GroupMenuSettingsPanel {
                node_states: group_menus,
            })
            .into(),
            ErasedGroup(TooltipSettingsPanel {
                tooltip_settings: &self.tooltip_settings_group,
            })
            .into(),
            ErasedGroup(WindowMenuBarSwitch { window_menu_bar }).into(),
            ErasedGroup(LauncherSettingsPanel { app_launcher_menu }).into(),
        ]
    }
}
