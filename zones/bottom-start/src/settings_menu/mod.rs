use sottomano_surfaces::menu_handles::{
    menu_labels::MenuLabel, zone_menu_keys::BottomStartMenuKey,
};
pub mod launcher_settings_group;
pub mod menu_appearance_group;
pub mod menu_bar_switch_group;
pub mod menu_behaviour_group;
pub mod menu_routing;
pub mod notification_popups_group;
pub mod notification_sounds_group;
pub mod panels_group;
pub mod screen_edge_group;
pub mod shell_settings;
pub mod sidebar_settings_group;
pub mod theme_group;
pub mod tooltips_group;
pub mod window_list_settings_group;
pub mod windows_group;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::{
    group_indicators::node_tree::{MenuGroup, panel_node::PanelNode},
    group_menus::group_menu_presentation::MenuBehaviour,
};
use sottomano_surfaces::{
    menu_handles::menu_group_keys::SettingsGroupKey,
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use self::{
    launcher_settings_group::LauncherSettingsGroup,
    menu_appearance_group::MenuAppearanceGroup,
    menu_bar_switch_group::{MenuBarSwitchInput, WindowMenuBarSwitch},
    menu_behaviour_group::MenuBehaviourGroup,
    menu_routing::SettingsMenuMessage,
    notification_popups_group::{NotificationPopupsGroup, ToastArrangement},
    notification_sounds_group::NotificationSoundsGroup,
    panels_group::PanelsGroup,
    screen_edge_group::ScreenEdgeGroup,
    shell_settings::ShellSettings,
    sidebar_settings_group::SidebarSettingsGroup,
    theme_group::ThemeGroup,
    tooltips_group::TooltipsGroup,
    window_list_settings_group::WindowListSettingsGroup,
    windows_group::WindowsGroup,
};

pub struct SettingsMenu {
    pub groups: BTreeMap<SettingsGroupKey, Box<dyn MenuGroup<SettingsMenu>>>,
}

#[derive(Clone, Copy)]
pub struct SettingsParentState<'parent> {
    pub shell_settings: &'parent ShellSettings,
    pub scheme: ColorMode,
    pub workspace_switcher: &'parent WorkspaceSwitcher,
    pub window_list: &'parent WindowList,
    pub toast_arrangement: ToastArrangement,
    pub menu_behaviour: MenuBehaviour,
    pub menu_bar: MenuBarSwitchInput<'parent>,
}

#[derive(Clone, Copy)]
pub struct SettingsInput<'menu> {
    pub parent_state: SettingsParentState<'menu>,
    pub config: &'menu Config,
}

impl Default for SettingsMenu {
    fn default() -> Self {
        let groups: [(SettingsGroupKey, Box<dyn MenuGroup<SettingsMenu>>); 14] = [
            (SettingsGroupKey::Theme, Box::<ThemeGroup>::default()),
            (SettingsGroupKey::Panels, Box::<PanelsGroup>::default()),
            (
                SettingsGroupKey::SidebarSettings,
                Box::<SidebarSettingsGroup>::default(),
            ),
            (SettingsGroupKey::Tooltips, Box::<TooltipsGroup>::default()),
            (
                SettingsGroupKey::NotificationPopups,
                Box::<NotificationPopupsGroup>::default(),
            ),
            (
                SettingsGroupKey::ScreenEdge,
                Box::<ScreenEdgeGroup>::default(),
            ),
            (SettingsGroupKey::Windows, Box::<WindowsGroup>::default()),
            (
                SettingsGroupKey::WindowListSettings,
                Box::<WindowListSettingsGroup>::default(),
            ),
            (
                SettingsGroupKey::LauncherSettings,
                Box::<LauncherSettingsGroup>::default(),
            ),
            (
                SettingsGroupKey::UrgencySounds,
                Box::new(NotificationSoundsGroup::urgency_chimes()),
            ),
            (
                SettingsGroupKey::CategorySounds,
                Box::new(NotificationSoundsGroup::categories()),
            ),
            (
                SettingsGroupKey::Menus,
                Box::<MenuAppearanceGroup>::default(),
            ),
            (
                SettingsGroupKey::MenuBehaviour,
                Box::<MenuBehaviourGroup>::default(),
            ),
            (
                SettingsGroupKey::WindowMenuBarSwitch,
                Box::<WindowMenuBarSwitch>::default(),
            ),
        ];
        Self {
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<SettingsGroupKey> for SettingsMenu {
    type Output = dyn MenuGroup<SettingsMenu>;

    fn index(&self, key: SettingsGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for SettingsMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(BottomStartMenuKey::Settings).title)
    }
}

impl PanelNode for SettingsMenu {
    type ChildKey = SettingsGroupKey;
    type Child = dyn MenuGroup<SettingsMenu>;
    type ChildMessage = SettingsMenuMessage;
    type ChildInput<'parent> = SettingsInput<'parent>;
    type Message = SettingsMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = SettingsGroupKey> {
        self.groups.keys().copied()
    }
}
