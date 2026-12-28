pub mod launcher_settings_group;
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

use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, panel_node::PanelNode};
use sottomano_shell_themes::theme_overrides::LayerOverrides;
use sottomano_surfaces::{
    menu_handles::{group_menu_topic::GroupMenuTopic, menu_group_keys::SettingsGroupKey},
    window_list::workspace_window_rows::WindowList,
    workspace_switcher::switcher_state::WorkspaceSwitcher,
};
use sottomano_system_commands::compositor_rule_files::CompositorRulesFile;
use sottomano_system_readings::screen_brightness_color::solar_switch_schedule::ColorMode;
use sottomano_toml_config::Config;

use self::{
    launcher_settings_group::LauncherSettingsGroup,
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
    pub shell_settings: ShellSettings,
    pub groups: BTreeMap<SettingsGroupKey, Box<dyn MenuGroup<SettingsMenu>>>,
}

#[derive(Clone, Copy)]
pub struct SettingsParentState<'parent> {
    pub scheme: ColorMode,
    pub menu_overrides: LayerOverrides,
    pub workspace_switcher: &'parent WorkspaceSwitcher,
    pub window_list: &'parent WindowList,
    pub toast_arrangement: ToastArrangement,
}

#[derive(Clone, Copy)]
pub struct SettingsInput<'menu> {
    pub shell_settings: &'menu ShellSettings,
    pub parent_state: SettingsParentState<'menu>,
    pub config: &'menu Config,
}

impl From<CompositorRulesFile> for SettingsMenu {
    fn from(compositor_rules: CompositorRulesFile) -> Self {
        let groups: [(SettingsGroupKey, Box<dyn MenuGroup<SettingsMenu>>); 11] = [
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
        ];
        Self {
            shell_settings: ShellSettings::from(compositor_rules),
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
        formatter.write_str(GroupMenuTopic::Settings.title())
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
