use sottomano_system_readings::desktop_windows_apps::desktop_entry_app_catalog::AppCategory;

use crate::{
    hover_cards::IndicatorKey, indicator_group_identity::IndicatorGroupIdentity,
    menu_handles::group_menu_topic::GroupMenuTopic,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLauncherSubmenu {
    Frequent,
    Category(AppCategory),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeKey {
    Panel,
    Menu(GroupMenuTopic),
    Group(IndicatorGroupIdentity),
    Row(IndicatorKey),
    Card(IndicatorKey),
    Section { card: IndicatorKey, title: String },
    DbusMenuItem(i32),
    LauncherSubmenu(AppLauncherSubmenu),
}
