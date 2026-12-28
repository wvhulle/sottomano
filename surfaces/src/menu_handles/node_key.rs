use std::borrow::Cow;

use sottomano_system_readings::desktop_windows_apps::application_menu_nodes::MenuItemId;

use crate::{
    menu_handles::menu_paths::MenuPath,
    node_paths::{IndicatorPath, group_paths::GroupPath},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum NodeKey {
    Menu(MenuPath),
    Group(GroupPath),
    Row(IndicatorPath),
    Section {
        owner: Box<NodeKey>,
        name: Cow<'static, str>,
    },
    MenuItem(MenuItemId),
}
