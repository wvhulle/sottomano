use std::sync::Arc;

use gamepad_steer_nintendo::Nintendo;
use gamepad_steer_playstation::PlayStation;
use gamepad_steer_proxy::{
    connected_gamepads::{ConnectedGamepad, PhysicalGamepadLink},
    gamepad_bindings::GamepadBindingsConfig,
    gamepad_roster::{ControllerCustody, DeviceDiscovery},
    player_indicators::ControllerMarking,
};
use gamepad_steer_steam::SteamController;
use gamepad_steer_xbox::Xbox;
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
mod wifi_band_use;

pub use self::{
    controller_discovery_failure::{DiscoveryGroup, DiscoveryMessage},
    controller_group::{ControllerGroup, ControllerMessage},
    family_controllers::FamilyControllers,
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
    pub marking: ControllerMarking<'roster>,
}

#[derive(Clone, Copy)]
pub struct ControllerRowFromParent<'parent> {
    pub network_links: NetworkLinkReadings<'parent>,
    pub gamepad_state: &'parent GamepadState,
    pub bindings: &'parent GamepadBindingsConfig,
    pub gamepad: &'parent ConnectedGamepad,
    pub link: &'parent PhysicalGamepadLink,
    pub marking: ControllerMarking<'parent>,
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
            marking: controller.marking,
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
    pub(super) fn controllers_in_player_order(&self) -> Vec<RosterController<'_>> {
        self.roster
            .get()
            .into_iter()
            .flat_map(|roster| {
                roster
                    .physical_controllers_in_player_order()
                    .into_iter()
                    .map(|physical| RosterController {
                        bindings: &roster.bindings,
                        gamepad: physical.gamepad,
                        link: physical.link,
                        marking: roster.controller_marking(physical.gamepad, physical.link),
                    })
            })
            .collect()
    }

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
