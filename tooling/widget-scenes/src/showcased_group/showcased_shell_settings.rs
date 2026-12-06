use sottomano_menus::{
    group_indicators::panel_node::{ErasedGroup, ErasedNode},
    group_menus::{group_menu_settings::GroupMenuSettingsPanel, group_menu_state::NodeStates},
    panel_menus::settings_menu::{
        compositor_styling_group::{
            CompositorStylingGroup, styling_group_indicators::CompositorStylingPanel,
        },
        notification_settings_group::{NotificationSettingsGroup, NotificationSettingsPanel},
        panel_settings_group::{PanelSettingsGroup, PanelSettingsPanel},
        sidebar_settings_group::{SidebarSettingsGroup, SidebarSettingsPanel},
    },
};
use sottomano_surfaces::{
    notification_toasts::NotificationSettings, window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};

pub struct ShowcasedShellSettings {
    pub panels: PanelSettingsGroup,
    pub sidebar: SidebarSettingsGroup,
    pub notifications: NotificationSettingsGroup,
    pub menus: NodeStates,
    pub compositor_styling: CompositorStylingGroup,
    pub window_list: WindowList,
    pub workspace_switcher: WorkspaceSwitcher,
}

impl ShowcasedShellSettings {
    pub(super) fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        vec![
            ErasedGroup(PanelSettingsPanel {
                panel_settings: &self.panels,
                window_list: &self.window_list,
            })
            .into(),
            ErasedGroup(SidebarSettingsPanel {
                sidebar_settings: &self.sidebar,
                workspace_switcher: &self.workspace_switcher,
            })
            .into(),
            ErasedGroup(NotificationSettingsPanel {
                notification_settings: &self.notifications,
                toast_arrangement: NotificationSettings::default().toast_arrangement,
            })
            .into(),
            ErasedGroup(CompositorStylingPanel {
                styling: &self.compositor_styling,
            })
            .into(),
            ErasedGroup(GroupMenuSettingsPanel {
                node_states: &self.menus,
            })
            .into(),
        ]
    }
}
