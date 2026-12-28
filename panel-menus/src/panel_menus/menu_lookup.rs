use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{CardOffer, CascadeGroup, GroupFilling, ListedMenu, NodeTarget},
    group_menus::{group_menu_presentation::EmptyGroupListing, group_menu_view::MenuHandleLook},
    panel_zones::ZoneHandles,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    menu_handles::{
        menu_paths::{BarKey, MenuPath, ZonePath},
        node_key::NodeKey,
    },
};
use sottomano_toml_config::Config;

use super::{PanelMenus, ShellReadings, menu_routing::PanelMenusMessage};
use crate::panel_bars::BarInput;

impl PanelMenus {
    const fn bar_input<'menus>(
        &'menus self,
        shell_readings: ShellReadings<'menus>,
        clock: Clock,
    ) -> BarInput<'menus> {
        BarInput {
            shared_state: &self.shared_state,
            shell_readings,
            clock,
        }
    }

    #[must_use]
    pub fn listed_menus(&self) -> Vec<ListedMenu> {
        self.bars
            .values()
            .flat_map(|bar| bar.listed_menus())
            .collect()
    }

    #[must_use]
    pub fn zone_view<'menus>(
        &'menus self,
        zone: ZonePath,
        handles: ZoneHandles<'menus>,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> Element<'menus, PanelMenusMessage> {
        let input = self.bar_input(shell_readings, clock);
        self[BarKey::from(zone)].zone_view(zone, handles, input, config, clock)
    }

    #[must_use]
    pub fn menu_view<'menus>(
        &'menus self,
        menu: MenuPath,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> Element<'menus, PanelMenusMessage> {
        let input = self.bar_input(shell_readings, clock);
        self[BarKey::from(menu)].menu_view(menu, input, config, clock)
    }

    #[must_use]
    pub fn cascade_groups<'menus>(
        &'menus self,
        menu: MenuPath,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'menus, PanelMenusMessage>> {
        let input = self.bar_input(shell_readings, clock);
        let groups = self[BarKey::from(menu)].cascade_groups(
            menu,
            input,
            config,
            clock,
            layout,
            open_submenus,
        );
        match shell_readings.menu_behaviour.empty_group_listing {
            EmptyGroupListing::Shown => groups,
            EmptyGroupListing::Hidden => groups
                .into_iter()
                .filter(|group| group.filling == GroupFilling::Filled)
                .collect(),
        }
    }

    #[must_use]
    pub fn card<'menus>(
        &'menus self,
        menu: MenuPath,
        card_target: &NodeTarget,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> CardOffer {
        let input = self.bar_input(shell_readings, clock);
        self[BarKey::from(menu)].card(menu, card_target, input, config, clock)
    }

    #[must_use]
    pub fn handle_look<'menus>(
        &'menus self,
        menu: MenuPath,
        shell_readings: ShellReadings<'menus>,
        clock: Clock,
    ) -> MenuHandleLook {
        self[BarKey::from(menu)].handle_look(menu, self.bar_input(shell_readings, clock))
    }

    pub(super) fn bar_subscriptions<'menus>(
        &'menus self,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> impl Iterator<Item = Subscription<PanelMenusMessage>> {
        let input = self.bar_input(shell_readings, clock);
        self.bars
            .values()
            .map(move |bar| bar.subscription(input, config))
    }
}
