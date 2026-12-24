use std::mem;

use corredo::popovers::{
    CascadeOrientation, MenuEntry, MenuSubmenu, NestedMenuAction, NestedMenuSurfaces,
};
use iced::Element;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{CascadeGroup, MenuFocus, NodeOpening},
    group_menus::{
        group_menu_state::{GroupMenuMessage, GroupMenuTopic},
        group_menu_view::TopicMenuNode,
        menu_rows::menu_row::{MenuAppearance, configured_nested_menu},
    },
};
use sottomano_shell_themes::layer_appearance::LayerAppearance;
use sottomano_surfaces::{
    indicator_group_identity::IndicatorGroupIdentity, menu_handles::node_key::NodeKey,
};

use crate::{group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction};

pub enum MenuContents<'model> {
    Groups {
        groups: Vec<CascadeGroup<'model, GroupEvent>>,
        side_card: SideCard<'model>,
    },
    Entries(Vec<MenuEntry<'model, NodeKey, GroupEvent>>),
}

pub enum SideCard<'model> {
    Absent,
    Shown(Element<'model, GroupEvent>),
}

#[derive(PartialEq, Eq)]
enum InspectedGroup {
    Nothing,
    Holding(IndicatorGroupIdentity),
}

fn menu_action(topic: GroupMenuTopic) -> impl Fn(NestedMenuAction<NodeKey>) -> GroupEvent + use<> {
    move |action| {
        GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(
            GroupMenuMessage::Menu {
                menu: topic,
                action,
            },
        ))
    }
}

#[must_use]
pub fn topic_menu_surfaces<'model>(
    topic_menu: &TopicMenuNode<'model>,
    contents: MenuContents<'model>,
    appearance: &LayerAppearance,
    side_cards: LayerAppearance,
    orientation: CascadeOrientation,
) -> Option<NestedMenuSurfaces<'model, GroupEvent>> {
    let group_menus = topic_menu.group_menus;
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
        menu_action(topic_menu.topic),
        topic_menu.config,
        MenuAppearance {
            submenus: *appearance,
            side_cards,
            presentation: group_menus.presentation,
            orientation,
        },
    )
}
