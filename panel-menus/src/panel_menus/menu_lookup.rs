use corredo::popovers::MenuRowLayout;
use iced::{Element, widget::Row};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{CardOffer, CascadeGroup},
    group_menus::group_menu_view::MenuHandleLook,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::IndicatorKey,
    menu_handles::{node_key::NodeKey, zone_menu_keys::PanelMenuKey},
};
use sottomano_toml_config::Config;

use super::{PanelMenus, ShellReadings, menu_routing::PanelMenusMessage};

fn lifted_cascades<ZoneMessage: Clone + 'static>(
    cascade_groups: Vec<CascadeGroup<'_, ZoneMessage>>,
    lift: fn(ZoneMessage) -> PanelMenusMessage,
) -> Vec<CascadeGroup<'_, PanelMenusMessage>> {
    cascade_groups
        .into_iter()
        .map(|cascade_group| cascade_group.map(lift))
        .collect()
}

impl PanelMenus {
    #[must_use]
    pub fn menu_view<'menus>(
        &'menus self,
        menu_key: PanelMenuKey,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> Element<'menus, PanelMenusMessage> {
        match menu_key {
            PanelMenuKey::TopStart(menu_key) => self.top_start[menu_key]
                .view(
                    &self.top_end.gaming.readings.gamepad_state.controllers,
                    config,
                    clock,
                )
                .map(PanelMenusMessage::TopStart),
            PanelMenuKey::TopCenter(menu_key) => self.top_center[menu_key]
                .view(
                    shell_readings.agenda_state(&self.location, clock),
                    config,
                    clock,
                )
                .map(PanelMenusMessage::TopCenter),
            PanelMenuKey::TopEnd(menu_key) => self.top_end[menu_key]
                .view(
                    shell_readings.top_end_state(&self.bottom_end),
                    config,
                    clock,
                )
                .map(PanelMenusMessage::TopEnd),
            PanelMenuKey::BottomStart(menu_key) => self.bottom_start[menu_key]
                .view(
                    shell_readings.bottom_start_state(
                        &self.top_end,
                        self.bottom_start.settings.shell_settings.launcher,
                    ),
                    config,
                    clock,
                )
                .map(PanelMenusMessage::BottomStart),
            PanelMenuKey::BottomEnd(menu_key) => self.bottom_end[menu_key]
                .view(shell_readings.session_state(), config, clock)
                .map(PanelMenusMessage::BottomEnd),
            PanelMenuKey::WindowMenuBar => Row::new().into(),
        }
    }

    #[must_use]
    pub fn cascade_groups<'menus>(
        &'menus self,
        menu_key: PanelMenuKey,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'menus, PanelMenusMessage>> {
        match menu_key {
            PanelMenuKey::TopStart(menu_key) => lifted_cascades(
                self.top_start[menu_key].cascade_groups(
                    &self.top_end.gaming.readings.gamepad_state.controllers,
                    config,
                    clock,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::TopStart,
            ),
            PanelMenuKey::TopCenter(menu_key) => lifted_cascades(
                self.top_center[menu_key].cascade_groups(
                    shell_readings.agenda_state(&self.location, clock),
                    config,
                    clock,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::TopCenter,
            ),
            PanelMenuKey::TopEnd(menu_key) => lifted_cascades(
                self.top_end[menu_key].cascade_groups(
                    shell_readings.top_end_state(&self.bottom_end),
                    config,
                    clock,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::TopEnd,
            ),
            PanelMenuKey::BottomStart(menu_key) => lifted_cascades(
                self.bottom_start[menu_key].cascade_groups(
                    shell_readings.bottom_start_state(
                        &self.top_end,
                        self.bottom_start.settings.shell_settings.launcher,
                    ),
                    config,
                    clock,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::BottomStart,
            ),
            PanelMenuKey::BottomEnd(menu_key) => lifted_cascades(
                self.bottom_end[menu_key].cascade_groups(
                    shell_readings.session_state(),
                    config,
                    clock,
                    layout,
                    open_submenus,
                ),
                PanelMenusMessage::BottomEnd,
            ),
            PanelMenuKey::WindowMenuBar => Vec::new(),
        }
    }

    #[must_use]
    pub fn card<'menus>(
        &'menus self,
        menu_key: PanelMenuKey,
        indicator_key: &IndicatorKey,
        shell_readings: ShellReadings<'menus>,
        config: &'menus Config,
        clock: Clock,
    ) -> CardOffer {
        match menu_key {
            PanelMenuKey::TopStart(menu_key) => self.top_start[menu_key].card(
                indicator_key,
                &self.top_end.gaming.readings.gamepad_state.controllers,
                config,
                clock,
            ),
            PanelMenuKey::TopCenter(menu_key) => self.top_center[menu_key].card(
                indicator_key,
                shell_readings.agenda_state(&self.location, clock),
                config,
                clock,
            ),
            PanelMenuKey::TopEnd(menu_key) => self.top_end[menu_key].card(
                indicator_key,
                shell_readings.top_end_state(&self.bottom_end),
                config,
                clock,
            ),
            PanelMenuKey::BottomStart(menu_key) => self.bottom_start[menu_key].card(
                indicator_key,
                shell_readings.bottom_start_state(
                    &self.top_end,
                    self.bottom_start.settings.shell_settings.launcher,
                ),
                config,
                clock,
            ),
            PanelMenuKey::BottomEnd(menu_key) => self.bottom_end[menu_key].card(
                indicator_key,
                shell_readings.session_state(),
                config,
                clock,
            ),
            PanelMenuKey::WindowMenuBar => CardOffer::NoCard,
        }
    }

    #[must_use]
    pub fn handle_look<'menus>(
        &'menus self,
        menu_key: PanelMenuKey,
        shell_readings: ShellReadings<'menus>,
        clock: Clock,
    ) -> MenuHandleLook {
        match menu_key {
            PanelMenuKey::TopStart(menu_key) => self.top_start[menu_key]
                .handle_look(&self.top_end.gaming.readings.gamepad_state.controllers),
            PanelMenuKey::TopCenter(menu_key) => self.top_center[menu_key]
                .handle_look(shell_readings.agenda_state(&self.location, clock)),
            PanelMenuKey::TopEnd(menu_key) => {
                self.top_end[menu_key].handle_look(shell_readings.top_end_state(&self.bottom_end))
            }
            PanelMenuKey::BottomStart(menu_key) => {
                self.bottom_start[menu_key].handle_look(shell_readings.bottom_start_state(
                    &self.top_end,
                    self.bottom_start.settings.shell_settings.launcher,
                ))
            }
            PanelMenuKey::BottomEnd(menu_key) => {
                self.bottom_end[menu_key].handle_look(shell_readings.session_state())
            }
            PanelMenuKey::WindowMenuBar => MenuHandleLook::default(),
        }
    }
}
