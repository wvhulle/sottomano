use gamepad_steer_proxy::{
    compositor_custody::ControllerCustody,
    connected_gamepads::{ConnectedGamepad, PhysicalGamepadLink},
    player_indicators::ControllerMarking,
};
use sottomano_panel_nodes::{
    gamepad_steer_properties::{DeviceDiscovery, GamepadBindingsConfig},
    group_indicators::toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::{background_work::SourceDelivery, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::gamepad_steer_properties::{
    CompositorControllersSource, ConnectedControllersSource, DeviceDiscoverySource,
    GamepadBindingsConfigSource, RadioSurroundingsSource,
};

mod compositor_driving;
mod connected_controller;
mod controller_battery;
mod controller_discovery_failure;
mod controller_discovery_group;
pub(crate) mod controller_group;
mod controller_link;
mod controller_marking_labels;
mod gamepad_steer_feeds;
mod steam_firmware;
mod steam_input_route;
mod steam_radio;
mod usb_cable;

pub use self::{
    controller_discovery_group::{DiscoveryGroup, DiscoveryMessage},
    controller_group::{ControllerGroup, ControllerIndicatorMessage, ControllerMessage},
};

type SteerReading<Carrier> = Box<SourceDelivery<Carrier>>;

#[derive(Debug, Clone)]
pub enum SteerPropertyReading {
    Controllers(SteerReading<ConnectedControllersSource>),
    Bindings(SteerReading<GamepadBindingsConfigSource>),
    CompositorControllers(SteerReading<CompositorControllersSource>),
    Discovery(SteerReading<DeviceDiscoverySource>),
    RadioSurroundings(SteerReading<RadioSurroundingsSource>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupReconciling {
    Needed,
    Unneeded,
}

#[derive(Clone, Copy)]
pub struct ControllerInput<'parent> {
    pub gamepad_state: &'parent GamepadState,
    pub bindings: &'parent GamepadBindingsConfig,
    pub gamepad: &'parent ConnectedGamepad,
    pub link: &'parent PhysicalGamepadLink,
    pub marking: ControllerMarking<'parent>,
}

impl ControllerInput<'_> {
    fn custody(self) -> ControllerCustody {
        self.gamepad_state.controller_custody(self.link)
    }
}

#[derive(Default)]
pub struct GamepadState {
    pub controllers: LatestSourceValue<ConnectedControllersSource>,
    pub bindings: LatestSourceValue<GamepadBindingsConfigSource>,
    pub compositor_controllers: LatestSourceValue<CompositorControllersSource>,
    pub discovery: LatestSourceValue<DeviceDiscoverySource>,
    pub radio_surroundings: LatestSourceValue<RadioSurroundingsSource>,
}

const fn custody_switch_position(controller_custody: ControllerCustody) -> SwitchPosition {
    match controller_custody {
        ControllerCustody::Compositor => SwitchPosition::On,
        ControllerCustody::HandedOver => SwitchPosition::Off,
    }
}

impl GamepadState {
    pub(super) fn receive_property(
        &mut self,
        reading: SteerPropertyReading,
        clock: Clock,
    ) -> GroupReconciling {
        match reading {
            SteerPropertyReading::Controllers(outcome) => {
                self.controllers.receive(*outcome, clock);
                GroupReconciling::Needed
            }
            SteerPropertyReading::Bindings(outcome) => {
                self.bindings.receive(*outcome, clock);
                GroupReconciling::Needed
            }
            SteerPropertyReading::CompositorControllers(outcome) => {
                self.compositor_controllers.receive(*outcome, clock);
                GroupReconciling::Unneeded
            }
            SteerPropertyReading::Discovery(outcome) => {
                self.discovery.receive(*outcome, clock);
                GroupReconciling::Unneeded
            }
            SteerPropertyReading::RadioSurroundings(outcome) => {
                self.radio_surroundings.receive(*outcome, clock);
                GroupReconciling::Unneeded
            }
        }
    }

    pub(super) fn controllers_in_player_order(&self) -> Vec<ControllerInput<'_>> {
        let Some(controllers) = self.controllers.get() else {
            return Vec::new();
        };
        let Some(bindings) = self.bindings.get() else {
            return Vec::new();
        };
        controllers
            .physical_controllers_in_player_order()
            .into_iter()
            .map(|physical| ControllerInput {
                gamepad_state: self,
                bindings,
                gamepad: physical.gamepad,
                link: physical.link,
                marking: controllers.controller_marking(physical.gamepad, physical.link),
            })
            .collect()
    }

    pub(super) fn connected_controller(&self, custody_key: &str) -> ControllerInput<'_> {
        self.controllers_in_player_order()
            .into_iter()
            .find(|controller| controller.link.custody_key() == custody_key)
            .expect("a controller group is removed together with its controller")
    }

    pub(super) fn controller_custody(&self, link: &PhysicalGamepadLink) -> ControllerCustody {
        self.compositor_controllers
            .get()
            .map_or(ControllerCustody::HandedOver, |compositor_controllers| {
                compositor_controllers.custody(link)
            })
    }

    pub(super) fn device_discovery(&self) -> DeviceDiscovery {
        self.discovery
            .get()
            .copied()
            .unwrap_or(DeviceDiscovery::Watching)
    }
}
