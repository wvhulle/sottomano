use sottomano_panel_nodes::group_indicators::node_tree::{
    ListedMenu, ZoneMenu, panel_node::PanelNode,
};
use sottomano_surfaces::menu_handles::{
    group_menu_topic::GroupMenuTopic, zone_menu_keys::PanelMenuKey,
};

use super::PanelMenus;

fn zone_menus<Zone>(
    zone: &Zone,
    panel_key: fn(Zone::ChildKey) -> PanelMenuKey,
) -> impl Iterator<Item = ListedMenu>
where
    Zone: PanelNode<ChildKey: Copy + Into<GroupMenuTopic>, Child: ZoneMenu<Zone>>,
{
    zone.child_keys().map(move |menu_key| ListedMenu {
        key: panel_key(menu_key),
        topic: menu_key.into(),
        groups: zone[menu_key].listed_groups(),
    })
}

impl PanelMenus {
    #[must_use]
    pub fn listed_menus(&self) -> Vec<ListedMenu> {
        zone_menus(&self.top_start, PanelMenuKey::TopStart)
            .chain(zone_menus(&self.top_center, PanelMenuKey::TopCenter))
            .chain(zone_menus(&self.top_end, PanelMenuKey::TopEnd))
            .chain(zone_menus(&self.bottom_start, PanelMenuKey::BottomStart))
            .chain(zone_menus(&self.bottom_end, PanelMenuKey::BottomEnd))
            .collect()
    }
}
