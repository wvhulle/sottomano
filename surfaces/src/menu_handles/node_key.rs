use std::borrow::Cow;

use sottomano_system_readings::desktop_windows_apps::{
    application_menu_nodes::MenuItemId, desktop_entry_app_catalog::AppCategory,
};

use crate::{
    hover_cards::IndicatorKey, indicator_group_identity::IndicatorGroupIdentity,
    menu_handles::group_menu_topic::GroupMenuTopic,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppLauncherSubmenu {
    Frequent,
    Category(AppCategory),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum NodeKey {
    Menu(GroupMenuTopic),
    Group(IndicatorGroupIdentity),
    Row(IndicatorKey),
    Section {
        owner: Box<NodeKey>,
        name: Cow<'static, str>,
    },
    MenuItem(MenuItemId),
    LauncherSubmenu(AppLauncherSubmenu),
}
