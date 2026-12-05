use corredo::popovers::{
    CascadeDirection, CascadeOrientation, MenuEntry, NestedMenuSurfaces, PopupGrowth,
};
use iced::Element;
use sottomano_menus::{
    group_indicators::{
        indicator_group_content::GroupEvent,
        indicator_group_interaction::IndicatorGroupInteraction, panel_node::NodeKey,
    },
    group_menus::{
        cascading_layout::popup_growth::growth_away_from,
        group_menu_state::{GroupMenuMessage, GroupMenuTopic, MenuTopicPresence},
        group_menu_view::InspectionCard,
        menu_rows::menu_row::{MenuAppearance, configured_nested_menu},
    },
};
use sottomano_surfaces::{
    hover_cards::{
        HoverTarget, PopupKind, hover_card_body::Section, hover_card_surfaces::CascadingMenu,
    },
    icon_catalog::window_icons::WindowAssets,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};

use crate::{desktop_shell::DesktopShell, shell_message::ShellInteraction};

impl DesktopShell {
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
        let direction = self.group_menu_orientation().direction;
        match target {
            HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::WindowMenuBar)) => self.cascading_menu(
                groups
                    .window_menu_bar
                    .menu_entries(&self.config, &self.icon_catalog, direction),
                GroupMenuTopic::WindowMenuBar,
            ),
            HoverTarget::Node(NodeKey::DbusMenuItem(top_menu_id)) => self.cascading_menu(
                groups.window_menu_bar.top_menu_entries(
                    *top_menu_id,
                    &self.config,
                    &self.icon_catalog,
                    direction,
                ),
                GroupMenuTopic::WindowMenuBar,
            ),
            HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::Applications)) => {
                let app_card_view = |sections: Vec<Section>| {
                    self.inspection_card(&sections)
                        .view(&self.config)
                        .map(|card| card.map(GroupEvent::Popup))
                };
                self.cascading_menu(
                    groups.app_launcher_menu.menu_entries(
                        &self.icon_catalog,
                        &self.config,
                        self.menu_output(),
                        &app_card_view,
                        direction,
                    ),
                    GroupMenuTopic::Applications,
                )
            }
            HoverTarget::Node(NodeKey::Menu(GroupMenuTopic::SessionPower)) => self.cascading_menu(
                groups
                    .panel_menus
                    .session_power
                    .session_power_group
                    .menu_entries(
                        &self.config,
                        groups.panel_menus.session.idle_pause_groups.idle_chain(),
                        direction,
                    ),
                GroupMenuTopic::SessionPower,
            ),
            HoverTarget::Node(NodeKey::Menu(topic)) => self.group_menu_surfaces(*topic),
            HoverTarget::Node(NodeKey::Row(indicator_key))
                if indicator_key.group
                    == IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tray) =>
            {
                self.cascading_menu(
                    groups.panel_menus.session.tray_group.menu_entries_named(
                        &indicator_key.name,
                        &self.config,
                        &self.icon_catalog,
                        direction,
                    ),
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
                .settings
                .tooltip_settings_group
                .layer
                .appearance(),
            presentation: group_menus.presentation,
            orientation: self.group_menu_orientation(),
        }
    }

    fn inspection_card<'sections>(
        &self,
        sections: &'sections [Section],
    ) -> InspectionCard<'sections, '_> {
        InspectionCard {
            sections,
            card_appearance: self.menu_appearance().side_cards,
            assets: self.window_assets(),
            clock: self.clock,
        }
    }

    fn group_menu_surfaces(
        &self,
        topic: GroupMenuTopic,
    ) -> Option<NestedMenuSurfaces<'_, ShellInteraction>> {
        let appearance = self.menu_appearance();
        self.topic_group_menu(topic)
            .surfaces(
                &appearance.submenus,
                appearance.side_cards,
                appearance.orientation,
                self.clock,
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
