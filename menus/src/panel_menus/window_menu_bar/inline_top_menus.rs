use corredo::{
    panel_button::panel_button,
    popovers::{CascadeDirection, MenuEntry, NestedMenuOpenTrigger},
    transitions::ExpansionState,
};
use iced::Element;
use sottomano_surfaces::{
    desktop_panels::panel_screen_edge::panel_edge,
    hover_cards::{HoverTarget, hoverable},
    icon_catalog::drawable_icon_catalog::{DrawableIconSources, IconCatalog},
    shell_theme::{engaged_looks::label_looks, status_look::StatusLook},
};
use sottomano_system_readings::desktop_windows_apps::application_menu_nodes::{
    MenuLabel, MenuNode,
};
use sottomano_toml_config::{Config, screen_edges::Position};

use super::{WindowMenuBar, WindowMenuBarInteraction, menu_bar_switch::WindowMenuBarLayout};
use crate::{
    group_indicators::{indicator_group_content::GroupEvent, panel_node::NodeKey},
    group_menus::menu_node_entries::menu_node_entries,
};

impl WindowMenuBar {
    #[must_use]
    pub fn shows_inline_top_menus(&self) -> bool {
        self.shows_top_menus() && self.window_menu_bar_layout == WindowMenuBarLayout::InlineTopMenus
    }

    pub(super) fn top_menu_children(
        &self,
        top_menu: &MenuNode,
        config: &Config,
        icon_catalog: &IconCatalog,
        direction: CascadeDirection,
    ) -> Vec<MenuEntry<'static, NodeKey, GroupEvent>> {
        menu_node_entries(
            &top_menu.children,
            config,
            DrawableIconSources {
                icon_catalog,
                pixmap_handles: &self.pixmap_handles,
            },
            &|item_id| GroupEvent::from(WindowMenuBarInteraction::ItemPressed(item_id)),
            direction,
        )
    }

    #[must_use]
    pub fn top_menu_entries(
        &self,
        top_menu_id: i32,
        config: &Config,
        icon_catalog: &IconCatalog,
        direction: CascadeDirection,
    ) -> Vec<MenuEntry<'static, NodeKey, GroupEvent>> {
        self.top_menus()
            .iter()
            .filter(|top_menu| top_menu.id == top_menu_id)
            .flat_map(|top_menu| self.top_menu_children(top_menu, config, icon_catalog, direction))
            .collect()
    }

    pub fn inline_handle_views<'view>(
        &'view self,
        config: &'view Config,
        panel_position: Position,
        open_trigger: NestedMenuOpenTrigger,
        menu_expansion: impl Fn(&HoverTarget) -> ExpansionState,
    ) -> Vec<Element<'view, GroupEvent>> {
        self.top_menus()
            .iter()
            .filter_map(|top_menu| {
                let MenuLabel::Labelled(top_menu_label) = &top_menu.label else {
                    return None;
                };
                let hover_target = HoverTarget::Node(NodeKey::DbusMenuItem(top_menu.id));
                let opened = menu_expansion(&hover_target);
                Some(hoverable(
                    open_trigger,
                    panel_button(
                        label_looks(
                            top_menu_label.clone(),
                            &config.theme.font,
                            StatusLook::default(),
                        ),
                        panel_edge(panel_position),
                    )
                    .opened(opened)
                    .into(),
                    hover_target,
                    GroupEvent::from,
                ))
            })
            .collect()
    }
}
