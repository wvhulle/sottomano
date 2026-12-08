use sottomano_panel_nodes::group_indicators::node_tree::BusLink;
use sottomano_system_readings::{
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
use sottomano_panel_nodes::group_indicators::{
    node_tree::{NodeStateMessage, RestoredStates},
    toggle_control::SwitchPosition,
};
use sottomano_system_readings::{
    SnapshotFetch,
    gamepad_controller_input::{
        accelerometer_report_timing::ReportTiming,
        evdev_gamepad_devices::{
            ButtonEdge, ConnectedGamepad, ControllerIdentity, GamepadOrigin, GamepadTransport,
            PhysicalGamepadLink,
        },
        gamepad_input_machine::{GamepadInput, GamepadStreamSettings, PointerGate},
    },
    network_connectivity::{ethernet_connection::Ethernet, wifi_connection::Wifi},
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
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
    Input(GamepadInput),
    DrivingControllersLoaded(BTreeSet<String>),
    KernelErrors(Vec<DeviceKernelError>),
    Wifi(Box<SnapshotFetch<Wifi>>),
    Ethernet(Box<SnapshotFetch<Ethernet>>),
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
    pub readings: &'parent GamepadReadings,
    pub gamepad: &'parent ConnectedGamepad,
    pub link: &'parent PhysicalGamepadLink,
}

impl<'parent> ControllerRowFromParent<'parent> {
    #[must_use]
    pub fn connected_controller(self, config: &'parent Config) -> ConnectedController<'parent> {
        ConnectedController {
            gamepad: self.gamepad,
            bindings: &config.panel_menus.gaming.gamepad,
            custody: self.readings.controller_custody(self.gamepad.slot),
            marking: self.readings.controller_marking(self.gamepad, self.link),
        }
    }
}

#[derive(Default)]
pub struct GamepadReadings {
    pub controllers: Vec<ConnectedGamepad>,
    pub report_timings: BTreeMap<usize, ReportTiming>,
    pub kernel_errors: Vec<DeviceKernelError>,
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

impl GamepadReadings {
    pub(super) fn controller_custody(&self, slot: usize) -> ControllerCustody {
        match self.physical_link(slot) {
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
        self.controllers
            .iter()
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

    pub(super) fn receive_roster(&mut self, controllers: Vec<ConnectedGamepad>) {
        let connected = |slot: &usize| controllers.iter().any(|gamepad| gamepad.slot == *slot);
        self.report_timings.retain(|slot, _| connected(slot));
        self.controllers = controllers;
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

    pub(super) fn physical_controllers(
        &self,
    ) -> impl Iterator<Item = (&ConnectedGamepad, &PhysicalGamepadLink)> {
        self.controllers
            .iter()
            .filter_map(|controller| match &controller.origin {
                GamepadOrigin::Physical(link) => Some((controller, link)),
                GamepadOrigin::Virtual => None,
            })
    }

    fn physical_link(&self, slot: usize) -> Option<&PhysicalGamepadLink> {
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

    pub(super) fn bluetooth_address(&self, slot: usize) -> Option<&str> {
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

pub struct GamepadGroup {
    pub readings: GamepadReadings,
    pub controller_groups: BTreeMap<String, ControllerGroup>,
    pub discovery: DiscoveryGroup,
    pub stored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
}

impl Default for GamepadGroup {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Disconnected,
            readings: GamepadReadings::default(),
            controller_groups: BTreeMap::new(),
            discovery: DiscoveryGroup::default(),
            stored: RestoredStates::Unrestored,
        }
    }
}
