use std::mem;

use corredo::popovers::{CascadeOrientation, MenuEntry, MenuSubmenu, NestedMenuSurfaces};
use sottomano_surfaces::{
    indicator_group_identity::IndicatorGroupIdentity, menu_handles::node_key::NodeKey,
    shell_theme::shell_layer_appearance::LayerAppearance,
};

use super::{MenuContents, SideCard, TopicMenuNode, menu_action};
use crate::{
    group_indicators::{
        group_events::GroupEvent,
        node_tree::{MenuFocus, NodeOpening},
    },
    group_menus::menu_rows::menu_row::{MenuAppearance, configured_nested_menu},
};

#[derive(PartialEq, Eq)]
enum InspectedGroup {
    Nothing,
    Holding(IndicatorGroupIdentity),
}

impl<'model> TopicMenuNode<'model> {
    #[must_use]
    pub fn surfaces(
        self,
        contents: MenuContents<'model>,
        appearance: &LayerAppearance,
        side_cards: LayerAppearance,
        orientation: CascadeOrientation,
    ) -> Option<NestedMenuSurfaces<'model, GroupEvent>> {
        let group_menus = self.group_menus;
        let menu_entries = match contents {
            MenuContents::Entries(entries) => entries,
            MenuContents::Groups { groups, side_card } => {
                let inspected_group = match group_menus.focus() {
                    MenuFocus::Row(key) => InspectedGroup::Holding(key.group),
                    MenuFocus::Group(_)
                    | MenuFocus::Menu(_)
                    | MenuFocus::Closed
                    | MenuFocus::PanelCard(_) => InspectedGroup::Nothing,
                };
                let mut side_card = side_card;
                groups
                    .into_iter()
                    .map(|group| {
                        let group_key = NodeKey::Group(group.identity.clone());
                        if group_menus.opening(&group_key) == NodeOpening::Closed {
                            return MenuSubmenu::unopened(group_key, group.header).into();
                        }
                        let holds_inspected =
                            inspected_group == InspectedGroup::Holding(group.identity.clone());
                        let submenu = MenuSubmenu::new(
                            group_key,
                            group.header,
                            group.rows.into_iter().map(MenuEntry::Item),
                        );
                        if !holds_inspected {
                            return submenu.into();
                        }
                        match mem::replace(&mut side_card, SideCard::Absent) {
                            SideCard::Shown(card) => submenu.beside_selected(card).into(),
                            SideCard::Absent => submenu.into(),
                        }
                    })
                    .collect()
            }
        };
        configured_nested_menu(
            menu_entries,
            &group_menus.inspection.cascade,
            menu_action(self.topic),
            self.config,
            MenuAppearance {
                submenus: *appearance,
                side_cards,
                presentation: group_menus.presentation,
                orientation,
            },
        )
    }
}
