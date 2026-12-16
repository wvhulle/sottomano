use gamepad_steer_client::{
    connected_gamepads::{ConnectedGamepad, ControllerIdentity, PhysicalGamepadLink},
    gamepad_roster::GamepadRoster,
    player_indicators::PlayerIndicator,
};

use crate::gaming_menu::gamepad_group::{
    GamepadState, RosterController, connected_controller::ControllerMarking,
};

impl GamepadState {
    pub(super) fn controllers_in_player_order(&self) -> Vec<RosterController<'_>> {
        let mut ordered: Vec<RosterController<'_>> = self
            .roster
            .get()
            .into_iter()
            .flat_map(|roster| {
                roster
                    .physical_controllers()
                    .map(|(gamepad, link)| RosterController {
                        bindings: &roster.bindings,
                        gamepad,
                        link,
                    })
            })
            .collect();
        ordered.sort_by(|left, right| {
            (&left.link.player_indicator, left.gamepad.slot)
                .cmp(&(&right.link.player_indicator, right.gamepad.slot))
        });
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
