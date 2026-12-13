use corredo::popovers::{
    CascadeDirection, CascadeOrientation, IconColumn, MenuEntry, MenuRowLayout, NestedMenuSurfaces,
    PopupGrowth,
};
use iced::Element;
use sottomano_bottom_end_zone::{BottomEndMessage, session_menu::menu_routing::SessionMenuMessage};
use sottomano_compositor_model::compositor_backend::CompositorBackend;
use sottomano_panel_menus::{
    group_events::GroupEvent,
    group_menu_cascade::{MenuContents, SideCard, topic_menu_surfaces},
    indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        app_launcher_menu_entries::app_launcher_entries, menu_routing::PanelMenusMessage,
    },
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::MenuFocus,
    group_menus::{
        cascading_layout::popup_growth::growth_away_from,
        group_menu_state::{GroupMenuMessage, GroupMenuTopic, MenuTopicPresence},
        group_menu_view::InspectionCard,
        menu_rows::menu_row::{MenuAppearance, configured_nested_menu},
    },
};
use sottomano_surfaces::{
    hover_cards::{
        HoverTarget, PopupKind,
        hover_card_body::{Section, shown_hover_card::HoverCard},
        hover_card_surfaces::CascadingMenu,
    },
    icon_catalog::window_icons::WindowAssets,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
    menu_handles::node_key::NodeKey,
};
use sottomano_top_end_zone::{
    TopEndMessage, session_power_menu::menu_routing::SessionPowerMenuMessage,
};

use crate::{desktop_shell::DesktopShell, shell_message::ShellInteraction};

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
            Some(HoverTarget::Node(NodeKey::DbusMenuItem(_))) => MenuTopicPresence::RecentlyOpen,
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
        let groups = &self.panel_contents;
        match target {
            HoverTarget::Node(NodeKey::DbusMenuItem(top_menu_id)) => self.cascading_menu(
                groups.window_menu_bar.top_menu_entries(
                    *top_menu_id,
                    &self.config,
                    &self.icon_catalog,
                ),
                GroupMenuTopic::WindowMenuBar,
            ),
            HoverTarget::Node(NodeKey::Menu(topic)) => self.group_menu_surfaces(*topic),
            HoverTarget::Node(NodeKey::Row(indicator_key))
                if indicator_key.group
                    == IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tray) =>
            {
                self.cascading_menu(
                    groups
                        .panel_menus
                        .bottom_end
                        .session
                        .tray_group
                        .menu_entries_named(&indicator_key.name, &self.config, &self.icon_catalog)
                        .into_iter()
                        .map(|entry| {
                            entry.map(|message| {
                                GroupEvent::from(IndicatorGroupInteraction::PanelMenus(
                                    PanelMenusMessage::BottomEnd(BottomEndMessage::Session(
                                        SessionMenuMessage::Tray(message),
                                    )),
                                ))
                            })
                        })
                        .collect(),
                    GroupMenuTopic::Session,
                )
            }
            _ => None,
        }
    }

    fn cascading_menu<'view>(
        &'view self,
        entries: Vec<MenuEntry<'view, NodeKey, GroupEvent>>,
        menu: GroupMenuTopic,
    ) -> Option<NestedMenuSurfaces<'view, ShellInteraction>> {
        configured_nested_menu(
            entries,
            &self.panel_contents.group_menus.inspection.cascade,
            move |action| {
                GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(
                    GroupMenuMessage::Menu { menu, action },
                ))
            },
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
                .tooltip_settings_group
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

    fn topic_menu_contents(&self, topic: GroupMenuTopic) -> MenuContents<'_> {
        let contents = &self.panel_contents;
        let config = &self.config;
        let icon_catalog = &self.icon_catalog;
        match topic {
            GroupMenuTopic::WindowMenuBar => {
                MenuContents::Entries(contents.window_menu_bar.menu_entries(config, icon_catalog))
            }
            GroupMenuTopic::Applications => {
                let app_card_view = |sections: Vec<Section>| {
                    let hover_card = HoverCard::new(sections, Vec::new(), Vec::new());
                    Some(
                        self.inspection_card(&hover_card)
                            .view(config)
                            .map(GroupEvent::Popup),
                    )
                };
                MenuContents::Entries(app_launcher_entries(
                    &contents.app_launcher_menu,
                    icon_catalog,
                    config,
                    self.clock,
                    self.menu_output(),
                    &app_card_view,
                ))
            }
            GroupMenuTopic::SessionPower => MenuContents::Entries(
                contents
                    .panel_menus
                    .top_end
                    .session_power
                    .session_power_group
                    .menu_entries(
                        config,
                        contents
                            .panel_menus
                            .bottom_end
                            .session
                            .idle_pause_groups
                            .chain_state
                            .idle_chain(),
                    )
                    .into_iter()
                    .map(|entry| {
                        entry.map(|message| {
                            GroupEvent::from(IndicatorGroupInteraction::PanelMenus(
                                PanelMenusMessage::TopEnd(TopEndMessage::SessionPower(
                                    SessionPowerMenuMessage::SessionPower(message),
                                )),
                            ))
                        })
                    })
                    .collect(),
            ),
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
            | GroupMenuTopic::Home => MenuContents::Groups {
                groups: self
                    .topic_cascade_groups(topic, MenuRowLayout::in_panel(IconColumn::Reserved)),
                side_card: self.inspected_side_card(),
            },
        }
    }

    fn inspected_side_card(&self) -> SideCard<'_> {
        let MenuFocus::Row(key) = self.panel_contents.group_menus.focus() else {
            return SideCard::Absent;
        };
        let Some(row_card) = self.row_card(&key) else {
            return SideCard::Absent;
        };
        let hover_card = HoverCard {
            alerts: self.panel_alerts.summaries.row_lines(&key),
            ..row_card
        };
        SideCard::Shown(
            self.inspection_card(&hover_card)
                .view(&self.config)
                .map(GroupEvent::Popup),
        )
    }

    fn group_menu_surfaces(
        &self,
        topic: GroupMenuTopic,
    ) -> Option<NestedMenuSurfaces<'_, ShellInteraction>> {
        let appearance = self.menu_appearance();
        topic_menu_surfaces(
            &self.topic_menu(topic),
            self.topic_menu_contents(topic),
            &appearance.submenus,
            appearance.side_cards,
            appearance.orientation,
        )
        .map(|surfaces| surfaces.map(ShellInteraction::from))
    }

    #[must_use]
    pub fn window_assets(&self) -> WindowAssets<'_> {
        WindowAssets {
            icon_catalog: &self.icon_catalog,
            desktop_entries: &self.desktop_entries,
            favicons: &self.favicons,
            controller_artwork: &self.controller_artwork,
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
