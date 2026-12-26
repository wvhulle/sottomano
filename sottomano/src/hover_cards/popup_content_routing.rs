use corredo::popovers::{
    BesideRow, CascadeDirection, CascadeOrientation, IconColumn, MenuEntry, MenuRowLayout,
    NestedMenuAction, NestedMenuSurfaces, PopupGrowth,
};
use iced::Element;
use sottomano_bottom_end_zone::{
    BottomEndMessage,
    session_menu::{menu_routing::SessionMenuMessage, tray_group::TrayMessage},
};
use sottomano_bottom_start_zone::applications_menu::menu_routing::ApplicationsMenuMessage;
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::MenuFocus,
    group_menus::{
        cascading_layout::popup_growth::growth_away_from,
        group_menu_state::{GroupMenuMessage, GroupMenuTopic, MenuTopicPresence},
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
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    menu_handles::node_key::NodeKey,
};

use crate::{desktop_shell::DesktopShell, shell_message::ShellInteraction};

fn applications_event(message: ApplicationsMenuMessage) -> GroupEvent {
    GroupEvent::from(IndicatorGroupInteraction::PanelMenus(
        PanelMenusMessage::from(message),
    ))
}

fn menu_action(menu: GroupMenuTopic) -> impl Fn(NestedMenuAction<NodeKey>) -> GroupEvent {
    move |action| {
        GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(
            GroupMenuMessage::Menu { menu, action },
        ))
    }
}

fn tray_event(message: TrayMessage) -> GroupEvent {
    GroupEvent::from(IndicatorGroupInteraction::PanelMenus(
        PanelMenusMessage::BottomEnd(BottomEndMessage::Session(SessionMenuMessage::Tray(message))),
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

    pub(crate) fn menu_output(&self) -> &str {
        self.hover_card
            .menu
            .transition
            .placement()
            .map_or("", |placement| placement.output.as_str())
    }

    pub(crate) fn open_group_menu(&self) -> Option<GroupMenuTopic> {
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
                .topic_presence(GroupMenuTopic::WindowMenuBar),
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
                    .window_menu_bar
                    .top_menu_entries(*top_menu_id, config, icon_catalog),
                |open_submenu| {
                    contents
                        .window_menu_bar
                        .submenu_entries(open_submenu, config, icon_catalog)
                },
                BesideRow::Nothing,
                GroupMenuTopic::WindowMenuBar,
            ),
            HoverTarget::Node(NodeKey::Menu(topic)) => self.group_menu_surfaces(*topic),
            HoverTarget::Node(NodeKey::Row(indicator_key))
                if indicator_key.group
                    == IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tray) =>
            {
                let tray_group = &contents.panel_menus.bottom_end.session.tray_group;
                self.cascading_menu(
                    tray_group
                        .menu_entries_named(&indicator_key.name, config, icon_catalog)
                        .into_iter()
                        .map(|entry| entry.map(tray_event))
                        .collect(),
                    |open_submenu| {
                        tray_group
                            .submenu_entries_named(
                                &indicator_key.name,
                                open_submenu,
                                config,
                                icon_catalog,
                            )
                            .into_iter()
                            .map(|entry| entry.map(tray_event))
                            .collect()
                    },
                    BesideRow::Nothing,
                    GroupMenuTopic::Session,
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
        menu: GroupMenuTopic,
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
            submenus: group_menus.layer.appearance(),
            side_cards: self
                .panel_contents
                .panel_menus
                .bottom_start
                .settings
                .tooltips_group
                .layer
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
        let Some(row_card) = self.row_card(&key) else {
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
        topic: GroupMenuTopic,
    ) -> Option<NestedMenuSurfaces<'_, ShellInteraction>> {
        let contents = &self.panel_contents;
        let config = &self.config;
        let icon_catalog = &self.icon_catalog;
        let layout = MenuRowLayout::in_panel(IconColumn::Reserved);
        match topic {
            GroupMenuTopic::WindowMenuBar => self.cascading_menu(
                contents.window_menu_bar.menu_entries(config),
                |open_submenu| {
                    contents
                        .window_menu_bar
                        .submenu_entries(open_submenu, config, icon_catalog)
                },
                BesideRow::Nothing,
                topic,
            ),
            GroupMenuTopic::Applications => {
                let bottom_start = &contents.panel_menus.bottom_start;
                let input = bottom_start.applications_input(icon_catalog);
                let output = self.menu_output();
                self.cascading_menu(
                    bottom_start
                        .applications
                        .submenus(config, self.clock, layout, input, output)
                        .into_iter()
                        .map(|entry| entry.map(applications_event))
                        .collect(),
                    |open_submenu| match open_submenu {
                        NodeKey::Group(open_group) => bottom_start
                            .applications
                            .submenu_rows(open_group, config, layout, input, output)
                            .into_iter()
                            .map(|row| MenuEntry::Item(row.map(applications_event)))
                            .collect(),
                        NodeKey::Menu(_)
                        | NodeKey::Row(_)
                        | NodeKey::Section { .. }
                        | NodeKey::MenuItem(_) => Vec::new(),
                    },
                    self.inspected_side_card(),
                    topic,
                )
            }
            GroupMenuTopic::Hardware
            | GroupMenuTopic::Storage
            | GroupMenuTopic::Network
            | GroupMenuTopic::Agenda
            | GroupMenuTopic::Media
            | GroupMenuTopic::Display
            | GroupMenuTopic::Virtualization
            | GroupMenuTopic::Services
            | GroupMenuTopic::Session
            | GroupMenuTopic::Settings
            | GroupMenuTopic::Gaming
            | GroupMenuTopic::Home
            | GroupMenuTopic::SessionPower => group_cascade_menu(
                self.topic_cascade_groups(topic, layout),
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
