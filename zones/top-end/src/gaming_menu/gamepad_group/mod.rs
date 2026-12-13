use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{
    Source,
    gamepad_controller_input::evdev_gamepad_devices::gamepad_node_discovery::BluetoothAliasBus,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
mod button_role_actions;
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
mod sqlite_desktop_driving_controllers;
mod steam_firmware;
mod steam_input_route;
mod steam_radio;
mod usb_cable;
mod wifi_band_use;

use std::collections::{BTreeMap, BTreeSet};

use notulist_client::DictationCommand;
use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::{
        node_tree::{NodeStateMessage, RestoredStates},
        toggle_control::SwitchPosition,
    },
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        evdev_gamepad_devices::{
            ButtonEdge, ConnectedGamepad, ControllerIdentity, PhysicalGamepadLink,
        },
        gamepad_input_machine::{GamepadInput, GamepadStreamSettings, PointerGate},
    },
    network_connectivity::{ethernet_connection::Ethernet, wifi_connection::Wifi},
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrors,
};
use sottomano_toml_config::{
    Config,
    panel_menus::gaming_menu::gamepad_bindings::{
        ButtonRole, GamepadBindingsConfig, GamepadButton,
    },
};

use self::{
    button_role_actions::role_request, connected_controller::ConnectedController,
    controller_discovery_failure::ControllerDiscovery, controller_link::WiredFallback,
    wifi_band_use::WifiBandUse,
};
pub use self::{
    controller_discovery_failure::{DiscoveryGroup, DiscoveryMessage},
    controller_group::{ControllerGroup, ControllerMessage},
};

#[derive(Debug, Clone)]
pub enum GamepadMessage {
    Roster(Box<Result<Arc<GamepadRoster>, <GamepadRoster as Source>::SourceError>>),
    DrivingControllersLoaded(BTreeSet<String>),
    KernelErrors(Result<Arc<DeviceKernelErrors>, <DeviceKernelErrors as Source>::SourceError>),
    Wifi(Box<Result<Arc<Wifi>, <Wifi as Source>::SourceError>>),
    Ethernet(Box<Result<Arc<Ethernet>, <Ethernet as Source>::SourceError>>),
    Controller(String, ControllerMessage),
    Discovery(DiscoveryMessage),
    Shared(NodeStateMessage),
}

#[derive(Debug, Clone)]
pub enum Action {
    Idle,
    Compositor(CompositorRequest),
    Dictation(DictationCommand),
}

#[derive(Clone, Copy)]
pub struct ControllerRowFromParent<'parent> {
    pub gamepad_state: &'parent GamepadState,
    pub gamepad: &'parent ConnectedGamepad,
    pub link: &'parent PhysicalGamepadLink,
}

impl<'parent> ControllerRowFromParent<'parent> {
    #[must_use]
    pub fn connected_controller(self, config: &'parent Config) -> ConnectedController<'parent> {
        ConnectedController {
            roster: &self.gamepad_state.roster,
            gamepad: self.gamepad,
            bindings: &config.panel_menus.gaming.gamepad,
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
    pub kernel_errors: LatestSourceValue<DeviceKernelErrors>,
    pub wifi: LatestSourceValue<Wifi>,
    pub ethernet: LatestSourceValue<Ethernet>,
    pub wifi_band_use: WifiBandUse,
    pub wired_fallback: WiredFallback,
    pub compositor_driving_controllers: BTreeSet<String>,
    pub controller_discovery: ControllerDiscovery,
}

pub(super) fn controller_custody_key(link: &PhysicalGamepadLink) -> &str {
    match &link.identity {
        ControllerIdentity::Addressed {
            hardware_address, ..
        } => hardware_address,
        ControllerIdentity::Unaddressed => &link.kernel_device,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerCustody {
    Compositor,
    HandedOver,
}

impl From<ControllerCustody> for SwitchPosition {
    fn from(controller_custody: ControllerCustody) -> Self {
        match controller_custody {
            ControllerCustody::Compositor => SwitchPosition::On,
            ControllerCustody::HandedOver => SwitchPosition::Off,
        }
    }
}

impl GamepadState {
    pub(super) fn controller_custody(&self, slot: usize) -> ControllerCustody {
        match self
            .roster
            .get()
            .and_then(|roster| roster.physical_link(slot))
        {
            Some(link)
                if self
                    .compositor_driving_controllers
                    .contains(controller_custody_key(link)) =>
            {
                ControllerCustody::Compositor
            }
            _ => ControllerCustody::HandedOver,
        }
    }

    fn compositor_driving_slots(&self) -> impl Iterator<Item = usize> + '_ {
        self.roster
            .get()
            .into_iter()
            .flat_map(|roster| roster.controllers.iter())
            .map(|controller| controller.slot)
            .filter(|slot| self.controller_custody(*slot) == ControllerCustody::Compositor)
    }

    #[must_use]
    pub fn stream_settings(
        &self,
        bindings: &GamepadBindingsConfig,
        alias_bus: BluetoothAliasBus,
    ) -> GamepadStreamSettings {
        GamepadStreamSettings {
            steering: bindings.pointer_steering(),
            gate: PointerGate::driving_slots(self.compositor_driving_slots()),
            alias_bus,
        }
    }

    pub(super) fn input_action(
        &self,
        input: &GamepadInput,
        bindings: &GamepadBindingsConfig,
    ) -> Action {
        match input {
            GamepadInput::Button { slot, button, edge } => {
                self.button_action(*slot, *button, *edge, bindings)
            }
            GamepadInput::StickFlick {
                slot,
                stick,
                direction,
            } => match bindings.navigation.flick_action(*stick, *direction) {
                Some(action) if self.controller_custody(*slot) == ControllerCustody::Compositor => {
                    Action::Compositor(CompositorRequest::from(action))
                }
                Some(_) | None => Action::Idle,
            },
            GamepadInput::Roster(_)
            | GamepadInput::DiscoveryFailed(_)
            | GamepadInput::ReportTiming { .. } => Action::Idle,
        }
    }

    fn button_action(
        &self,
        slot: usize,
        button: GamepadButton,
        edge: ButtonEdge,
        bindings: &GamepadBindingsConfig,
    ) -> Action {
        let releasing_push_to_talk = edge == ButtonEdge::Released
            && bindings.claimed_role(button) == Some(ButtonRole::PushToTalk);
        if !releasing_push_to_talk && self.controller_custody(slot) != ControllerCustody::Compositor
        {
            return Action::Idle;
        }
        bindings
            .claimed_role(button)
            .and_then(|role| role_request(role, edge))
            .unwrap_or(Action::Idle)
    }
}

pub struct GamepadGroup {
    pub gamepad_state: GamepadState,
    pub controller_groups: BTreeMap<String, ControllerGroup>,
    pub discovery: DiscoveryGroup,
    pub stored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

impl Default for GamepadGroup {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Disconnected,
            gamepad_state: GamepadState::default(),
            controller_groups: BTreeMap::new(),
            discovery: DiscoveryGroup::default(),
            stored: RestoredStates::Unrestored,
        }
    }
}
