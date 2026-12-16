use std::{collections::BTreeMap, sync::Arc};

use gamepad_steer_client::{
    connected_gamepads::{ConnectedGamepad, PhysicalGamepadLink},
    gamepad_bindings::GamepadBindingsConfig,
    gamepad_roster::{ControllerCustody, DeviceDiscovery},
};
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::{
        node_tree::{BusLink, NodeStateMessage, RestoredStates},
        toggle_control::SwitchPosition,
    },
};
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{
    Source,
    network_connectivity::{ethernet_connection::Ethernet, wifi_connection::Wifi},
    system_protocol_clients::dbus_desktop_buses::{SessionBus, SystemBus},
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrors,
};

mod compositor_driving;
mod connected_controller;
mod controller_battery;
pub mod controller_button_labels;
mod controller_discovery_failure;
mod controller_group;
mod controller_group_card;
mod controller_group_rows;
mod controller_link;
mod diagram_anchor_mapping;
mod gamepad_collection;
mod steam_firmware;
mod steam_input_route;
mod steam_radio;
mod usb_cable;
mod wifi_band_use;

use self::connected_controller::ConnectedController;
pub use self::{
    controller_discovery_failure::{DiscoveryGroup, DiscoveryMessage},
    controller_group::{ControllerGroup, ControllerMessage},
};

#[derive(Debug, Clone)]
pub enum GamepadMessage {
    Roster(Box<Result<Arc<GamepadRoster>, <GamepadRoster as Source>::SourceError>>),
    Controller(String, ControllerMessage),
    Discovery(DiscoveryMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct NetworkLinkReadings<'parent> {
    pub wifi: &'parent LatestSourceValue<Wifi>,
    pub ethernet: &'parent LatestSourceValue<Ethernet>,
    pub kernel_errors: &'parent LatestSourceValue<DeviceKernelErrors>,
}

#[derive(Clone, Copy)]
pub struct RosterController<'roster> {
    pub bindings: &'roster GamepadBindingsConfig,
    pub gamepad: &'roster ConnectedGamepad,
    pub link: &'roster PhysicalGamepadLink,
}

#[derive(Clone, Copy)]
pub struct ControllerRowFromParent<'parent> {
    pub network_links: NetworkLinkReadings<'parent>,
    pub gamepad_state: &'parent GamepadState,
    pub bindings: &'parent GamepadBindingsConfig,
    pub gamepad: &'parent ConnectedGamepad,
    pub link: &'parent PhysicalGamepadLink,
}

impl<'parent> ControllerRowFromParent<'parent> {
    #[must_use]
    pub fn controller_row_input(
        network_links: NetworkLinkReadings<'parent>,
        gamepad_state: &'parent GamepadState,
        controller: RosterController<'parent>,
    ) -> Self {
        ControllerRowFromParent {
            network_links,
            gamepad_state,
            bindings: controller.bindings,
            gamepad: controller.gamepad,
            link: controller.link,
        }
    }
}

impl<'parent> ControllerRowFromParent<'parent> {
    #[must_use]
    pub fn connected_controller(self) -> ConnectedController<'parent> {
        ConnectedController {
            roster: &self.gamepad_state.roster,
            gamepad: self.gamepad,
            bindings: self.bindings,
            custody: self.gamepad_state.controller_custody(self.gamepad.slot),
            marking: self
                .gamepad_state
                .controller_marking(self.gamepad, self.link),
        }
    }
}

#[derive(Default)]
pub struct GamepadState {
    pub roster: LatestSourceValue<GamepadRoster>,
}

const fn custody_switch_position(controller_custody: ControllerCustody) -> SwitchPosition {
    match controller_custody {
        ControllerCustody::Compositor => SwitchPosition::On,
        ControllerCustody::HandedOver => SwitchPosition::Off,
    }
}

impl GamepadState {
    pub(super) fn controller_custody(&self, slot: usize) -> ControllerCustody {
        self.roster
            .get()
            .map_or(ControllerCustody::HandedOver, |roster| {
                roster.controller_custody(slot)
            })
    }

    pub(super) fn device_discovery(&self) -> DeviceDiscovery {
        self.roster
            .get()
            .map_or(DeviceDiscovery::Watching, |roster| roster.discovery)
    }
}

pub struct GamepadGroup {
    pub gamepad_state: GamepadState,
    pub controller_groups: BTreeMap<String, ControllerGroup>,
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
            controller_groups: BTreeMap::new(),
            discovery: DiscoveryGroup::default(),
            stored: RestoredStates::Unrestored,
        }
    }
}
