use sottomano_panel_nodes::{
    group_indicators::node_tree::{ListedGroup, ListedMenu, ZoneMenu, panel_node::PanelNode},
    group_menus::{
        group_menu_state::NodeStates, menu_appearance_group::MenuAppearanceGroup,
        menu_behaviour_group::MenuBehaviourGroup,
    },
};
use sottomano_surfaces::{
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::{
        group_menu_topic::GroupMenuTopic,
        zone_menu_keys::{BottomStartMenuKey, PanelMenuKey},
    },
};

use super::{PanelMenus, window_menu_bar::menu_bar_switch_group::WindowMenuBarSwitch};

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

fn menu_setting_groups(
    node_states: &NodeStates,
    menu_bar_switch: &WindowMenuBarSwitch,
) -> [ListedGroup; 3] {
    [
        ListedGroup::unfed::<MenuAppearanceGroup>(
            IndicatorGroupFamily::Menus,
            &node_states.appearance_group.indicators,
        ),
        ListedGroup::unfed::<MenuBehaviourGroup>(
            IndicatorGroupFamily::GroupMenuBehaviour,
            &node_states.behaviour_group.indicators,
        ),
        ListedGroup::unfed::<WindowMenuBarSwitch>(
            IndicatorGroupFamily::WindowMenuBarSwitch,
            &menu_bar_switch.indicators,
        ),
    ]
}

impl PanelMenus {
    #[must_use]
    pub fn listed_menus(
        &self,
        node_states: &NodeStates,
        menu_bar_switch: &WindowMenuBarSwitch,
    ) -> Vec<ListedMenu> {
        zone_menus(&self.top_start, PanelMenuKey::TopStart)
            .chain(zone_menus(&self.top_center, PanelMenuKey::TopCenter))
            .chain(zone_menus(&self.top_end, PanelMenuKey::TopEnd))
            .chain(zone_menus(&self.bottom_start, PanelMenuKey::BottomStart))
            .chain(zone_menus(&self.bottom_end, PanelMenuKey::BottomEnd))
            .map(|mut menu| {
                if menu.key == PanelMenuKey::BottomStart(BottomStartMenuKey::Settings) {
                    menu.groups
                        .extend(menu_setting_groups(node_states, menu_bar_switch));
                }
                menu
            })
            .collect()
    }
}
