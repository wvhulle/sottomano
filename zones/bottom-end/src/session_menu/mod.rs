use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{MenuGroup, panel_node::PanelNode};
use sottomano_surfaces::{
    icon_catalog::drawable_icon_catalog::IconCatalog,
    menu_handles::{
        menu_group_keys::SessionGroupKey, menu_labels::MenuLabel, zone_menu_keys::BottomEndMenuKey,
    },
};
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_toml_config::panel_menus::session_menu::tray::TrayConfig;

use self::{
    clipboard_group::ClipboardGroup,
    idle_pause_groups::{IdleChainState, IdlePauseGroups},
    login_session_group::LoginSessionGroup,
    menu_routing::SessionMenuMessage,
    tray_group::{TrayGroup, tray_items::TrayItems},
};

pub mod clipboard_group;
pub mod idle_pause_groups;
pub mod login_session_group;
pub mod menu_routing;
pub mod tray_group;

pub struct SessionMenu {
    pub groups: BTreeMap<SessionGroupKey, Box<dyn MenuGroup<SessionMenu>>>,
}

#[derive(Clone, Copy)]
pub struct SessionParentState<'parent> {
    pub chain_state: &'parent IdleChainState,
    pub tray: &'parent TrayItems,
    pub icon_catalog: &'parent IconCatalog,
    pub window_placement: &'parent Placement,
}

#[derive(Clone, Copy)]
pub struct SessionInput<'menu> {
    pub chain_state: &'menu IdleChainState,
    pub tray: &'menu TrayItems,
    pub tray_config: &'menu TrayConfig,
    pub icon_catalog: &'menu IconCatalog,
    pub window_placement: &'menu Placement,
}

impl Default for SessionMenu {
    fn default() -> Self {
        let groups: [(SessionGroupKey, Box<dyn MenuGroup<SessionMenu>>); 4] = [
            (SessionGroupKey::Clipboard, Box::<ClipboardGroup>::default()),
            (
                SessionGroupKey::IdlePause,
                Box::<IdlePauseGroups>::default(),
            ),
            (
                SessionGroupKey::LoginSession,
                Box::<LoginSessionGroup>::default(),
            ),
            (SessionGroupKey::Tray, Box::<TrayGroup>::default()),
        ];
        Self {
            groups: BTreeMap::from(groups),
        }
    }
}

impl Index<SessionGroupKey> for SessionMenu {
    type Output = dyn MenuGroup<SessionMenu>;

    fn index(&self, key: SessionGroupKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl Display for SessionMenu {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(MenuLabel::from(BottomEndMenuKey::Session).title)
    }
}

impl PanelNode for SessionMenu {
    type ChildKey = SessionGroupKey;
    type Child = dyn MenuGroup<SessionMenu>;
    type ChildMessage = SessionMenuMessage;
    type ChildInput<'parent> = SessionInput<'parent>;
    type Message = SessionMenuMessage;

    fn child_keys(&self) -> impl Iterator<Item = SessionGroupKey> {
        self.groups.keys().copied()
    }
}
