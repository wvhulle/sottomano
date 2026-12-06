use corredo::popovers::{
    CascadeDirection, CascadeOrientation, IconColumn, MenuEntry, MenuItem, MenuRowEmphasis,
    MenuRowLayout, MenuSubmenu, NestedMenuSurfaces, PanelSubmenus, anchor_marker,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::CardHeader,
    shell_theme::shell_layer_appearance::LayerAppearance,
};

use super::{InspectionCard, MenuContents, TopicMenuNode};
use crate::{
    group_indicators::{
        group_events::GroupEvent,
        panel_node::{DynGroup, ErasedNode, NodeKey, NodeOpening},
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
                .group_children(clock)
                .into_iter()
                .filter_map(|group| match group {
                    ErasedNode::Group(group) => Some(self.group_entry(
                        group.as_ref(),
                        orientation.direction,
                        side_cards,
                        clock,
                    )),
                    ErasedNode::Indicator(_) | ErasedNode::Section(_) | ErasedNode::Source(_) => {
                        None
                    }
                })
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
        group: &(dyn DynGroup<'model> + 'model),
        direction: CascadeDirection,
        side_cards: LayerAppearance,
        clock: Clock,
    ) -> MenuEntry<'model, NodeKey, GroupEvent> {
        let group_key = NodeKey::Group(group.identity());
        let header_layout =
            MenuRowLayout::in_panel(direction, IconColumn::Reserved, PanelSubmenus::Present);
        let header = group.menu_header(self.config, self.group_menus, header_layout, clock);
        match self.group_menus.opening(&group_key) {
            NodeOpening::Closed => MenuSubmenu::unopened(group_key, header).into(),
            NodeOpening::Opened => {
                let row_layout =
                    MenuRowLayout::in_panel(direction, IconColumn::Reserved, PanelSubmenus::Absent);
                let row_entries: Vec<MenuEntry<'model, NodeKey, GroupEvent>> = group
                    .listed_indicators(self.config, clock)
                    .into_iter()
                    .map(|listed| {
                        let row_opening =
                            self.group_menus.opening(&NodeKey::Row(listed.key.clone()));
                        let beside_card = match row_opening {
                            NodeOpening::Opened => listed
                                .indicator
                                .card(
                                    listed.indicator.press_actions(self.config),
                                    CardHeader::Unheaded,
                                    listed.key.clone(),
                                    self.group_menus
                                        .watch_of(&listed.key, listed.indicator.default_watch()),
                                    self.config,
                                    clock,
                                )
                                .map(|hover_card| {
                                    InspectionCard {
                                        hover_card: &hover_card,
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
                        let anchor_key = listed.key.clone();
                        let menu_item = MenuItem::new(
                            listed.indicator.menu_row(
                                listed.key,
                                self.config,
                                self.group_menus,
                                row_layout,
                                clock,
                            ),
                            emphasis,
                        )
                        .wrapped(move |element| anchor_marker(element, anchor_key));
                        match beside_card {
                            Some(card) => menu_item.beside(card).into(),
                            None => menu_item.into(),
                        }
                    })
                    .collect();
                MenuSubmenu::new(group_key, header, row_entries).into()
            }
        }
    }
}
