use corredo::popovers::{CascadeOrientation, NestedMenuSurfaces};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::PanelPinOrigin,
    shell_theme::shell_layer_appearance::LayerAppearance,
};

use super::{MenuContents, TopicMenuNode};
use crate::{
    group_indicators::{indicator_group_content::GroupEvent, panel_node::PanelNode},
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
                .children()
                .into_iter()
                .filter(|group| matches!(group.panel_pin(), PanelPinOrigin::Unpinned))
                .map(|group| group.menu_entry(orientation.direction, clock))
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
}
