use corredo::popovers::{
    BesideRow, CascadeDirection, CascadeOrientation, IconColumn, MenuEntry, MenuRowLayout,
    NestedMenuAction, NestedMenuSurfaces, PopupGrowth,
};
use iced::Element;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    session_menu::{menu_routing::SessionMenuMessage, tray_group::TrayMessage},
};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
    panel_bars::bottom_bar::BottomBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{CardOffer, MenuFocus, NodeTarget},
    group_menus::{
        cascading_layout::popup_growth::growth_away_from,
        group_menu_state::{GroupMenuMessage, MenuTopicPresence},
        group_menu_view::InspectionCard,
        menu_rows::menu_row::{MenuAppearance, configured_nested_menu, group_cascade_menu},
    },
};
use sottomano_surfaces::{
    hover_cards::{
        HoverTarget, PopupKind, hover_card_body::shown_hover_card::HoverCard,
        hover_card_surfaces::CascadingMenu,
    },
    icon_catalog::window_icons::WindowAssets,
    menu_handles::{
        menu_paths::{BottomMenuPath, MenuPath, TopMenuPath},
        node_key::NodeKey,
        zone_menu_keys::{BottomEndMenuKey, TopStartMenuKey},
    },
    node_paths::{
        IndicatorPath,
        indicator_paths::{BottomEndIndicatorPath, BottomIndicatorPath},
        session_paths::SessionIndicatorPath,
    },
};

use crate::{desktop_shell::DesktopShell, shell_message::ShellInteraction};

fn menu_action(menu: MenuPath) -> impl Fn(NestedMenuAction<NodeKey>) -> GroupEvent {
    move |action| {
        GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(
            GroupMenuMessage::Menu { menu, action },
        ))
    }
}

fn tray_event(message: TrayMessage) -> GroupEvent {
    GroupEvent::from(IndicatorGroupInteraction::PanelMenus(
        PanelMenusMessage::Bottom(BottomBarMessage::End(BottomEndMessage::Session(
            SessionMenuMessage::Tray(message),
        ))),
    ))
}

impl<Backend: CompositorBackend> DesktopShell<Backend> {
    pub(crate) fn menu_content(
        &self,
        target: &HoverTarget,
    ) -> Option<CascadingMenu<'_, ShellInteraction>> {
        let NestedMenuSurfaces {
            primary,
            satellites,
        } = self.cascading_menu_surfaces(target)?;
        Some(CascadingMenu {
            primary,
            satellites,
            orientation: self.group_menu_orientation(),
        })
    }

    pub(crate) fn popup_kind(&self, target: &HoverTarget) -> Option<PopupKind> {
        if self.cascading_menu_surfaces(target).is_some() {
            return Some(PopupKind::Menu);
        }
        self.described_hover_card(target)
            .map(|_| PopupKind::Tooltip)
    }

    fn group_menu_orientation(&self) -> CascadeOrientation {
        let Some((placement, anchor)) = self
            .hover_card
            .menu
            .transition
            .placement()
            .zip(self.hover_card.menu_anchor())
        else {
            return CascadeOrientation {
                direction: CascadeDirection::Rightward,
                growth: PopupGrowth::Downward,
            };
        };
        let output_width = self
            .outputs
            .get(&placement.output)
            .map_or(0.0, |output| output.logical_width as f32);
        CascadeOrientation::toward_room(anchor, growth_away_from(placement.position), output_width)
    }

    pub(crate) fn open_group_menu(&self) -> Option<MenuPath> {
        match self.hover_card.menu.target() {
            Some(HoverTarget::Node(NodeKey::Menu(topic))) => Some(*topic),
            _ => None,
        }
    }

    pub(crate) fn window_menu_bar_presence(&self) -> MenuTopicPresence {
        match self.hover_card.menu.target() {
            Some(HoverTarget::Node(NodeKey::MenuItem(_))) => MenuTopicPresence::RecentlyOpen,
            _ => self
                .panel_contents
                .group_menus
                .topic_presence(MenuPath::Top(TopMenuPath::Start(
                    TopStartMenuKey::WindowMenuBar,
                ))),
        }
    }

    fn cascading_menu_surfaces(
        &self,
        target: &HoverTarget,
    ) -> Option<NestedMenuSurfaces<'_, ShellInteraction>> {
        let contents = &self.panel_contents;
        let config = &self.config;
        let icon_catalog = &self.icon_catalog;
        match target {
            HoverTarget::Node(NodeKey::MenuItem(top_menu_id)) => self.cascading_menu(
                contents
                    .panel_menus
                    .shared_state
                    .window_menu_bar
                    .top_menu_entries(*top_menu_id, config, icon_catalog),
                |open_submenu| {
                    contents
                        .panel_menus
                        .shared_state
                        .window_menu_bar
                        .submenu_entries(open_submenu, config, icon_catalog)
                },
                BesideRow::Nothing,
                MenuPath::Top(TopMenuPath::Start(TopStartMenuKey::WindowMenuBar)),
            ),
            HoverTarget::Node(NodeKey::Menu(topic)) => self.group_menu_surfaces(*topic),
            HoverTarget::Node(NodeKey::Row(IndicatorPath::Bottom(BottomIndicatorPath::End(
                BottomEndIndicatorPath::Session(SessionIndicatorPath::Tray(item_key)),
            )))) => {
                let tray_group = &contents.panel_menus.shared_state.tray;
                self.cascading_menu(
                    tray_group
                        .item_menu_entries(item_key, config, icon_catalog)
                        .into_iter()
                        .map(|entry| entry.map(tray_event))
                        .collect(),
                    |open_submenu| {
                        tray_group
                            .item_submenu_entries(item_key, open_submenu, config, icon_catalog)
                            .into_iter()
                            .map(|entry| entry.map(tray_event))
                            .collect()
                    },
                    BesideRow::Nothing,
                    MenuPath::Bottom(BottomMenuPath::End(BottomEndMenuKey::Session)),
                )
            }
            _ => None,
        }
    }

    fn cascading_menu<'view>(
        &'view self,
        entries: Vec<MenuEntry<'view, NodeKey, GroupEvent>>,
        submenu_entries: impl FnMut(&NodeKey) -> Vec<MenuEntry<'view, NodeKey, GroupEvent>>,
        side_card: BesideRow<'view, GroupEvent>,
        menu: MenuPath,
    ) -> Option<NestedMenuSurfaces<'view, ShellInteraction>> {
        configured_nested_menu(
            entries,
            submenu_entries,
            side_card,
            &self.panel_contents.group_menus.inspection.cascade,
            menu_action(menu),
            &self.config,
            self.menu_appearance(),
        )
        .map(|surfaces| surfaces.map(ShellInteraction::from))
    }

    pub(crate) fn menu_appearance(&self) -> MenuAppearance {
        let group_menus = &self.panel_contents.group_menus;
        MenuAppearance {
            submenus: self
                .panel_contents
                .panel_menus
                .shared_state
                .shell_settings
                .menus
                .appearance(),
            side_cards: self
                .panel_contents
                .panel_menus
                .shared_state
                .shell_settings
                .tooltips
                .appearance(),
            presentation: group_menus.presentation,
            orientation: self.group_menu_orientation(),
        }
    }

    pub(crate) fn inspection_card<'card>(
        &self,
        hover_card: &'card HoverCard,
    ) -> InspectionCard<'card, '_> {
        InspectionCard {
            hover_card,
            card_appearance: self.menu_appearance().side_cards,
            assets: self.window_assets(),
            clock: self.clock,
        }
    }

    fn inspected_side_card(&self) -> BesideRow<'_, GroupEvent> {
        let MenuFocus::Row(key) = self.panel_contents.group_menus.focus() else {
            return BesideRow::Nothing;
        };
        let CardOffer::Card(row_card) = self.node_card(&NodeTarget::Row(key.clone())) else {
            return BesideRow::Nothing;
        };
        let hover_card = HoverCard {
            alerts: self.panel_alerts.row_lines.row_lines(&key),
            ..row_card
        };
        BesideRow::Card(
            self.inspection_card(&hover_card)
                .view(&self.config)
                .map(GroupEvent::Popup),
        )
    }

    fn group_menu_surfaces(
        &self,
        topic: MenuPath,
    ) -> Option<NestedMenuSurfaces<'_, ShellInteraction>> {
        let contents = &self.panel_contents;
        let config = &self.config;
        let icon_catalog = &self.icon_catalog;
        let layout = MenuRowLayout::in_panel(IconColumn::Reserved);
        match topic {
            MenuPath::Top(TopMenuPath::Start(TopStartMenuKey::WindowMenuBar)) => self
                .cascading_menu(
                    contents
                        .panel_menus
                        .shared_state
                        .window_menu_bar
                        .menu_entries(config),
                    |open_submenu| {
                        contents
                            .panel_menus
                            .shared_state
                            .window_menu_bar
                            .submenu_entries(open_submenu, config, icon_catalog)
                    },
                    BesideRow::Nothing,
                    topic,
                ),
            MenuPath::Top(
                TopMenuPath::Start(
                    TopStartMenuKey::Hardware | TopStartMenuKey::Storage | TopStartMenuKey::Network,
                )
                | TopMenuPath::Center(_)
                | TopMenuPath::End(_),
            )
            | MenuPath::Bottom(_) => group_cascade_menu(
                self.topic_cascade_groups(
                    topic,
                    layout,
                    &contents.group_menus.inspection.cascade.open_submenus,
                ),
                self.inspected_side_card(),
                &contents.group_menus.inspection.cascade,
                menu_action(topic),
                config,
                self.menu_appearance(),
            )
            .map(|surfaces| surfaces.map(ShellInteraction::from)),
        }
    }

    #[must_use]
    pub fn window_assets(&self) -> WindowAssets<'_> {
        WindowAssets {
            icon_catalog: &self.icon_catalog,
            desktop_entries: &self.desktop_entries,
            favicons: &self.favicons,
        }
    }

    pub(crate) fn hover_card_layer<'view>(
        &'view self,
        output: &str,
    ) -> Element<'view, ShellInteraction> {
        self.hover_card.view(
            output,
            &self.config,
            self.panel_contents.hover_card_surface_style(),
            self.window_assets(),
            |target: &HoverTarget| self.described_hover_card(target),
            |target: &HoverTarget| self.menu_content(target),
            self.clock,
        )
    }
}
