use gamepad_steer_nintendo::Nintendo;
use gamepad_steer_playstation::PlayStation;
use gamepad_steer_proxy::{
    compositor_custody::ControllerCustody,
    connected_gamepads::{ConnectedGamepad, PhysicalGamepadLink},
    player_indicators::ControllerMarking,
};
use gamepad_steer_steam::SteamController;
use gamepad_steer_xbox::Xbox;
use sottomano_panel_nodes::{
    gamepad_steer_properties::{DeviceDiscovery, GamepadBindingsConfig},
    group_indicators::{
        node_tree::{BusLink, NodeStateMessage, RestoredStates},
        toggle_control::SwitchPosition,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::SourceDelivery, clock::Clock},
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::{
    gamepad_steer_properties::{
        CompositorControllersSource, ConnectedControllersSource, DeviceDiscoverySource,
        GamepadBindingsConfigSource, RadioSurroundingsSource,
    },
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
};

mod compositor_driving;
mod connected_controller;
mod controller_battery;
mod controller_discovery_failure;
mod controller_group;
mod controller_group_card;
mod controller_link;
mod controller_marking_labels;
mod family_controllers;
mod gamepad_collection;
mod steam_firmware;
mod steam_input_route;
mod steam_radio;
mod usb_cable;

pub use self::{
    controller_discovery_failure::{DiscoveryGroup, DiscoveryMessage},
    controller_group::{ControllerGroup, ControllerMessage},
    family_controllers::FamilyControllers,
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

#[derive(Debug, Clone)]
pub enum GamepadMessage {
    SteerProperty(SteerPropertyReading),
    Controller(String, ControllerMessage),
    Discovery(DiscoveryMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct ShownController<'state> {
    pub bindings: &'state GamepadBindingsConfig,
    pub gamepad: &'state ConnectedGamepad,
    pub link: &'state PhysicalGamepadLink,
    pub marking: ControllerMarking<'state>,
}

#[derive(Clone, Copy)]
pub struct ControllerRowFromParent<'parent> {
    pub gamepad_state: &'parent GamepadState,
    pub bindings: &'parent GamepadBindingsConfig,
    pub gamepad: &'parent ConnectedGamepad,
    pub link: &'parent PhysicalGamepadLink,
    pub marking: ControllerMarking<'parent>,
}

impl<'parent> ControllerRowFromParent<'parent> {
    #[must_use]
    pub fn controller_row_input(
        gamepad_state: &'parent GamepadState,
        controller: ShownController<'parent>,
    ) -> Self {
        ControllerRowFromParent {
            gamepad_state,
            bindings: controller.bindings,
            gamepad: controller.gamepad,
            link: controller.link,
            marking: controller.marking,
        }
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

    pub(super) fn controllers_in_player_order(&self) -> Vec<ShownController<'_>> {
        let Some(controllers) = self.controllers.get() else {
            return Vec::new();
        };
        let Some(bindings) = self.bindings.get() else {
            return Vec::new();
        };
        controllers
            .physical_controllers_in_player_order()
            .into_iter()
            .map(|physical| ShownController {
                bindings,
                gamepad: physical.gamepad,
                link: physical.link,
                marking: controllers.controller_marking(physical.gamepad, physical.link),
            })
            .collect()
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

pub struct GamepadGroup {
    pub gamepad_state: GamepadState,
    pub playstation_controllers: FamilyControllers<PlayStation>,
    pub nintendo_controllers: FamilyControllers<Nintendo>,
    pub steam_controllers: FamilyControllers<SteamController>,
    pub xbox_layout_controllers: FamilyControllers<Xbox>,
    pub discovery: DiscoveryGroup,
    pub stored: RestoredStates,
    pub session_bus: BusLink<SessionBus>,
    pub system_bus: BusLink<SystemBus>,
}

impl Default for GamepadGroup {
    fn default() -> Self {
        Self {
            session_bus: BusLink::Connecting,
            system_bus: BusLink::Connecting,
            gamepad_state: GamepadState::default(),
            playstation_controllers: FamilyControllers::new(PlayStation),
            nintendo_controllers: FamilyControllers::new(Nintendo),
            steam_controllers: FamilyControllers::new(SteamController),
            xbox_layout_controllers: FamilyControllers::new(Xbox),
            discovery: DiscoveryGroup::default(),
            stored: RestoredStates::Unrestored,
        }
    }
}
