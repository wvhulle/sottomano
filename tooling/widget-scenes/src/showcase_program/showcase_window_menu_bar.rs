use corredo::popovers::{BesideRow, CascadeOrientation};
use iced::Element;
use sottomano_panel_menus::{
    group_events::GroupEvent, indicator_group_interaction::IndicatorGroupInteraction,
};
use sottomano_panel_nodes::group_menus::{
    cascading_layout::popup_growth::growth_away_from,
    group_menu_state::GroupMenuMessage,
    menu_rows::menu_row::{MenuAppearance, configured_nested_menu},
};
use sottomano_surfaces::{
    hover_cards::hover_card_surfaces::CascadingMenu,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopStartMenuKey},
};
use sottomano_system_readings::desktop_windows_apps::application_menu_nodes::MenuItemId;

use super::ShowcaseState;
use crate::{
    scenes::CANVAS,
    showcase_message::ShowcaseInteraction,
    showcased_group::{SHOWCASE_OUTPUT, ShowcasedGroup},
};

impl ShowcaseState {
    pub(super) fn window_top_menu_handles(&self) -> Option<Vec<Element<'_, ShowcaseInteraction>>> {
        let ShowcasedGroup::WindowMenuBar(menu_bar) = &self.group else {
            return None;
        };
        Some(
            menu_bar
                .group
                .inline_handle_views(
                    &self.config,
                    self.group.position(),
                    self.group_menus.presentation.open_trigger,
                    |target| self.hover_card.menu_expansion(target, SHOWCASE_OUTPUT),
                )
                .into_iter()
                .map(|element| element.map(ShowcaseInteraction::from))
                .collect(),
        )
    }

    pub(super) fn window_top_menu_cascade(
        &self,
        top_menu_id: MenuItemId,
    ) -> Option<CascadingMenu<'_, ShowcaseInteraction>> {
        let ShowcasedGroup::WindowMenuBar(menu_bar) = &self.group else {
            return None;
        };
        let orientation = CascadeOrientation::toward_room(
            self.hover_card.menu_anchor().unwrap_or_default(),
            growth_away_from(self.group.position()),
            CANVAS.width,
        );
        let surfaces = configured_nested_menu(
            menu_bar
                .group
                .top_menu_entries(top_menu_id, &self.config, &menu_bar.icon_catalog),
            |open_submenu| {
                menu_bar
                    .group
                    .submenu_entries(open_submenu, &self.config, &menu_bar.icon_catalog)
            },
            BesideRow::Nothing,
            &self.group_menus.inspection.cascade,
            |action| {
                GroupEvent::Interaction(IndicatorGroupInteraction::GroupMenus(
                    GroupMenuMessage::Menu {
                        menu: MenuPath::from(TopStartMenuKey::WindowMenuBar),
                        action,
                    },
                ))
            },
            &self.config,
            MenuAppearance {
                submenus: self.appearance.menus,
                side_cards: self.appearance.tooltips,
                presentation: self.group_menus.presentation,
                orientation,
            },
        )?
        .map(ShowcaseInteraction::from);
        Some(CascadingMenu {
            primary: surfaces.primary,
            satellites: surfaces.satellites,
            orientation,
        })
    }
}
