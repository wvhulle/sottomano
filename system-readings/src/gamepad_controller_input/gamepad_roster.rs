use std::collections::BTreeMap;

use futures::{Stream, StreamExt, future::ready};

use crate::{
    PushedSource, Source,
    gamepad_controller_input::{
        accelerometer_report_timing::ReportTiming,
        evdev_gamepad_devices::{
            ConnectedGamepad, ControllerIdentity, GamepadOrigin, GamepadTransport,
            PhysicalGamepadLink,
        },
        gamepad_input_machine::{GamepadInput, GamepadStreamSettings},
        gamepad_input_stream::gamepad_inputs,
    },
    source_loops::ChangeWatchFailure,
};

#[derive(Debug, Clone)]
pub struct GamepadRoster {
    pub controllers: Vec<ConnectedGamepad>,
    pub report_timings: BTreeMap<usize, ReportTiming>,
    pub latest_input: GamepadInput,
}

impl Default for GamepadRoster {
    fn default() -> Self {
        Self {
            controllers: Vec::new(),
            report_timings: BTreeMap::new(),
            latest_input: GamepadInput::Roster(Vec::new()),
        }
    }
}

impl Source for GamepadRoster {
    type SourceError = ChangeWatchFailure;
    type SourceInputs = GamepadStreamSettings;

    const NAME: &'static str = "Gamepads";
}

impl PushedSource for GamepadRoster {
    fn pushed_values(
        settings: GamepadStreamSettings,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        gamepad_inputs(settings).scan(GamepadRoster::default(), |roster, input| {
            let outcome = match input {
                GamepadInput::DiscoveryFailed(discovery_failure) => Err(discovery_failure),
                GamepadInput::Roster(controllers) => {
                    roster.receive_controllers(controllers.clone());
                    roster.latest_input = GamepadInput::Roster(controllers);
                    Ok(roster.clone())
                }
                GamepadInput::ReportTiming { slot, timing } => {
                    roster.report_timings.insert(slot, timing);
                    roster.latest_input = GamepadInput::ReportTiming { slot, timing };
                    Ok(roster.clone())
                }
                pressed @ (GamepadInput::Button { .. } | GamepadInput::StickFlick { .. }) => {
                    roster.latest_input = pressed;
                    Ok(roster.clone())
                }
            };
            ready(Some(outcome))
        })
    }
}

impl GamepadRoster {
    fn receive_controllers(&mut self, controllers: Vec<ConnectedGamepad>) {
        let connected = |slot: &usize| controllers.iter().any(|gamepad| gamepad.slot == *slot);
        self.report_timings.retain(|slot, _| connected(slot));
        self.controllers = controllers;
    }

    pub fn physical_controllers(
        &self,
    ) -> impl Iterator<Item = (&ConnectedGamepad, &PhysicalGamepadLink)> {
        self.controllers
            .iter()
            .filter_map(|controller| match &controller.origin {
                GamepadOrigin::Physical(link) => Some((controller, link)),
                GamepadOrigin::Virtual => None,
            })
    }

    #[must_use]
    pub fn physical_link(&self, slot: usize) -> Option<&PhysicalGamepadLink> {
        self.physical_controllers()
            .find(|(controller, _)| controller.slot == slot)
            .map(|(_, link)| link)
    }

    #[must_use]
    pub fn report_timing_for_address(&self, hardware_address: &str) -> Option<ReportTiming> {
        self.controllers
            .iter()
            .map(|controller| controller.slot)
            .find(|slot| {
                self.bluetooth_address(*slot)
                    .is_some_and(|address| address.eq_ignore_ascii_case(hardware_address))
            })
            .and_then(|slot| self.report_timings.get(&slot).copied())
    }

    #[must_use]
    pub fn bluetooth_address(&self, slot: usize) -> Option<&str> {
        let link = self.physical_link(slot)?;
        match (&link.transport, &link.identity) {
            (
                GamepadTransport::Bluetooth { .. },
                ControllerIdentity::Addressed {
                    hardware_address, ..
                },
            ) => Some(hardware_address),
            _ => None,
        }
    }
}
