use sottomano_panel_nodes::gamepad_roster::GamepadRoster;
use sottomano_system_readings::gamepad_controller_input::{
    evdev_gamepad_devices::{ConnectedGamepad, ControllerIdentity, PhysicalGamepadLink},
    player_indicator_leds::PlayerIndicator,
};

use crate::gaming_menu::gamepad_group::{GamepadState, connected_controller::ControllerMarking};

impl GamepadState {
    pub(super) fn controllers_in_player_order(
        &self,
    ) -> Vec<(&ConnectedGamepad, &PhysicalGamepadLink)> {
        let mut ordered: Vec<_> = self
            .roster
            .get()
            .into_iter()
            .flat_map(GamepadRoster::physical_controllers)
            .collect();
        ordered.sort_by(
            |(left_controller, left_link), (right_controller, right_link)| {
                (&left_link.player_indicator, left_controller.slot)
                    .cmp(&(&right_link.player_indicator, right_controller.slot))
            },
        );
        ordered
    }

    pub(super) fn controller_marking<'view>(
        &self,
        gamepad: &ConnectedGamepad,
        link: &'view PhysicalGamepadLink,
    ) -> ControllerMarking<'view> {
        let unlit_controller_count = self
            .roster
            .get()
            .into_iter()
            .flat_map(GamepadRoster::physical_controllers)
            .filter(|(_, other_link)| matches!(other_link.player_indicator, PlayerIndicator::Unlit))
            .count();
        match (&link.player_indicator, &link.identity) {
            (PlayerIndicator::Lit(lit_player), _) => ControllerMarking::PlayerLights(lit_player),
            (PlayerIndicator::Unlit, ControllerIdentity::Addressed { alias, .. })
                if unlit_controller_count > 1 && *alias != gamepad.name =>
            {
                ControllerMarking::PairedAlias(alias)
            }
            (PlayerIndicator::Unlit, _) => ControllerMarking::IconOnly,
        }
    }
}
