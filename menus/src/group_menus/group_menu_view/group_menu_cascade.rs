use corredo::popovers::{
    CascadeDirection, CascadeOrientation, IconColumn, MenuEntry, MenuItem, MenuRowEmphasis,
    MenuRowLayout, MenuSubmenu, NestedMenuSurfaces, PanelSubmenus, anchor_marker,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{CardHeader, hover_card_body::hover_card_source_delivery::HoverCard},
    shell_theme::shell_layer_appearance::LayerAppearance,
};

use super::{InspectionCard, MenuContents, TopicMenuNode};
use crate::{
    group_indicators::{
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, NodeKey, NodeOpening, NodePlacement, PanelNode},
    },
    group_menus::menu_rows::menu_row::{MenuAppearance, configured_nested_menu},
};

impl<'model> TopicMenuNode<'model> {
    #[must_use]
    pub fn surfaces(
        self,
        appearance: &LayerAppearance,
        side_cards: LayerAppearance,
        orientation: CascadeOrientation,
        clock: Clock,
    ) -> Option<NestedMenuSurfaces<'model, GroupEvent>> {
        let group_menus = self.group_menus;
        let config = self.config;
        let messenger = self.messenger();
        let menu_entries = match &self.contents {
            MenuContents::Entries(entries) => entries(orientation.direction),
            MenuContents::Groups => self
                .children(clock)
                .into_iter()
                .filter(|group| matches!(group.key(), NodeKey::Group(_)))
                .map(|group| self.group_entry(group, orientation.direction, side_cards, clock))
                .collect(),
        };
        configured_nested_menu(
            menu_entries,
            &group_menus.inspection.cascade,
            messenger.menu_action(),
            config,
            MenuAppearance {
                submenus: *appearance,
                side_cards,
                presentation: group_menus.presentation,
                orientation,
            },
        )
    }

    fn group_entry(
        &self,
        group: BoxedNode<'model>,
        direction: CascadeDirection,
        side_cards: LayerAppearance,
        clock: Clock,
    ) -> MenuEntry<'model, NodeKey, GroupEvent> {
        let group_key = group.key();
        let header_layout =
            MenuRowLayout::in_panel(direction, IconColumn::Reserved, PanelSubmenus::Present);
        match self.group_menus.opening(&group_key) {
            NodeOpening::Closed => MenuSubmenu::unopened(
                group_key,
                group.view(NodePlacement::InMenu(header_layout), clock),
            )
            .into(),
            NodeOpening::Opened => {
                let row_layout =
                    MenuRowLayout::in_panel(direction, IconColumn::Reserved, PanelSubmenus::Absent);
                let row_entries: Vec<MenuEntry<'model, NodeKey, GroupEvent>> = group
                    .children(clock)
                    .into_iter()
                    .filter_map(|row| match row.key() {
                        NodeKey::Row(indicator_key) => {
                            let row_opening = self
                                .group_menus
                                .opening(&NodeKey::Row(indicator_key.clone()));
                            let beside_card = match row_opening {
                                NodeOpening::Opened => row.hover_card(clock).map(|hover_card| {
                                    InspectionCard {
                                        hover_card: &HoverCard {
                                            header: CardHeader::Unheaded,
                                            ..hover_card
                                        },
                                        card_appearance: side_cards,
                                        assets: self.assets,
                                        clock,
                                    }
                                    .view(self.config)
                                    .map(GroupEvent::Popup)
                                }),
                                NodeOpening::Closed => None,
                            };
                            let emphasis = match row_opening {
                                NodeOpening::Opened => MenuRowEmphasis::Selected,
                                NodeOpening::Closed => MenuRowEmphasis::Plain,
                            };
                            let menu_item = MenuItem::new(
                                row.view(NodePlacement::InMenu(row_layout), clock),
                                emphasis,
                            )
                            .wrapped(move |element| anchor_marker(element, indicator_key));
                            Some(match beside_card {
                                Some(card) => menu_item.beside(card).into(),
                                None => menu_item.into(),
                            })
                        }
                        NodeKey::Menu(_)
                        | NodeKey::Group(_)
                        | NodeKey::Source { .. }
                        | NodeKey::DbusMenuItem(_)
                        | NodeKey::LauncherSubmenu(_) => None,
                    })
                    .collect();
                MenuSubmenu::new(
                    group_key,
                    group.view(NodePlacement::InMenu(header_layout), clock),
                    row_entries,
                )
                .into()
            }
        }
    }
}
