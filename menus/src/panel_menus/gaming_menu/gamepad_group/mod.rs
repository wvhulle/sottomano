use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_toml_config::Config;

use self::{
    compositor_driving_row::CompositorDrivingRow,
    connected_controller_row::ConnectedControllerRow,
    controller_battery_row::{ControllerBatteryIndicator, ControllerBatteryRow},
    controller_discovery_failure::{
        CONTROLLER_DISCOVERY_GROUP, ControllerDiscoveryFailureIndicator, ControllerDiscoveryRow,
    },
    controller_link_row::ControllerLinkRow,
    steam_firmware_row::{SteamFirmwareIndicator, SteamFirmwareRow},
    steam_radio_row::{SteamRadioIndicator, SteamRadioRow},
    usb_cable_row::{UsbCableIndicator, UsbCableRow},
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod button_role_actions;
mod compositor_driving_row;
mod connected_controller_row;
mod controller_battery_row;
pub mod controller_button_labels;
mod controller_discovery_failure;
mod controller_group_rows;
mod controller_link_row;
mod diagram_anchor_mapping;
mod sqlite_desktop_driving_controllers;
mod steam_firmware_row;
mod steam_input_route;
mod steam_radio_row;
mod usb_cable_row;
mod wifi_band_use;
use std::collections::{BTreeMap, BTreeSet};

use iced::{Subscription, Task};
use notulist_client::DictationCommand;
use sottomano_compositor_model::compositor_requests::CompositorRequest;
use sottomano_surfaces::background_runtime::background_work::{
    logged_failure_task, own_bus_snapshot_subscription,
};
use sottomano_system_commands::{
    network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_address,
    voice_dictation_input::notulist_dictation_commands::send_dictation_command,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    gamepad_controller_input::{
        accelerometer_report_timing::ReportTiming,
        evdev_gamepad_devices::{
            ButtonEdge, ConnectedGamepad, ControllerIdentity, GamepadOrigin, GamepadTransport,
            PhysicalGamepadLink,
        },
        gamepad_input_machine::{GamepadInput, GamepadStreamSettings, PointerGate},
        gamepad_input_stream::gamepad_inputs,
    },
    network_connectivity::{ethernet_connection::Ethernet, wifi_connection::Wifi},
    systemd_units_journal::journal_device_kernel_errors::{
        DeviceKernelError, device_kernel_error_windows,
    },
};
use sottomano_toml_config::panel_menus::gaming_menu::gamepad_bindings::{
    ButtonRole, GamepadBindingsConfig, GamepadButton,
};

use self::{
    button_role_actions::role_request, controller_discovery_failure::ControllerDiscovery,
    controller_link_row::WiredFallback, wifi_band_use::WifiBandUse,
};
use crate::{
    group_indicators::toggle_control::SwitchPosition,
    panel_menus::{
        menu_routing::PanelMenusMessage,
        menu_update::{MenuUpdate, ShellRequest},
    },
};

#[derive(Debug)]
pub enum GamepadMessage {
    Input(GamepadInput),
    DrivingControllersLoaded(BTreeSet<String>),
    KernelErrors(Vec<DeviceKernelError>),
    Wifi(Box<SnapshotDelivery<Wifi>>),
    Ethernet(Box<SnapshotDelivery<Ethernet>>),
}

#[derive(Debug, Clone, Copy)]
pub enum GamepadInteraction {
    DisconnectBluetooth { slot: usize },
    ToggleCompositorDriving { slot: usize },
}

#[derive(Debug, Clone)]
pub enum Action {
    Idle,
    Compositor(CompositorRequest),
    Dictation(DictationCommand),
    DisconnectBluetooth { hardware_address: String },
    SaveDrivingControllers(BTreeSet<String>),
}

impl From<Action> for MenuUpdate<GamepadMessage> {
    fn from(action: Action) -> Self {
        match action {
            Action::Idle => Task::none().into(),
            Action::Compositor(request) => ShellRequest::Compositor(request).into(),
            Action::Dictation(command) => logged_failure_task(
                format!("notulist {command:?}"),
                send_dictation_command(command),
            )
            .into(),
            Action::DisconnectBluetooth { hardware_address } => {
                logged_failure_task("disconnect Bluetooth controller".to_owned(), async move {
                    disconnect_bluetooth_address(hardware_address).await
                })
                .into()
            }
            Action::SaveDrivingControllers(driving_controllers) => logged_failure_task(
                "save gamepad compositor control".to_owned(),
                sqlite_desktop_driving_controllers::save(driving_controllers),
            )
            .into(),
        }
    }
}

#[derive(Default)]
pub struct GamepadGroup {
    controllers: Vec<ConnectedGamepad>,
    report_timings: BTreeMap<usize, ReportTiming>,
    kernel_errors: Vec<DeviceKernelError>,
    wifi_band_use: WifiBandUse,
    wired_fallback: WiredFallback,
    compositor_driving_controllers: BTreeSet<String>,
    controller_discovery: ControllerDiscovery,
}

fn controller_custody_key(link: &PhysicalGamepadLink) -> &str {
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

impl GamepadGroup {
    pub fn load() -> Task<GamepadMessage> {
        Task::perform(
            sqlite_desktop_driving_controllers::load(),
            GamepadMessage::DrivingControllersLoaded,
        )
    }

    fn controller_custody(&self, slot: usize) -> ControllerCustody {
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
    pub fn stream_settings(&self, bindings: &GamepadBindingsConfig) -> GamepadStreamSettings {
        GamepadStreamSettings {
            steering: bindings.pointer_steering(),
            gate: PointerGate::driving_slots(self.compositor_driving_slots()),
        }
    }

    pub fn subscription(&self, bindings: &GamepadBindingsConfig) -> Subscription<GamepadMessage> {
        Subscription::batch([
            Subscription::run_with(self.stream_settings(bindings), |settings| {
                gamepad_inputs(settings.clone())
            })
            .map(GamepadMessage::Input),
            Subscription::run(device_kernel_error_windows).map(GamepadMessage::KernelErrors),
        ])
    }

    pub(super) fn link_row_sources() -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            own_bus_snapshot_subscription::<Wifi, ()>((), |buses, ()| buses)
                .map(|delivery| GamepadMessage::Wifi(Box::new(delivery))),
            own_bus_snapshot_subscription::<Ethernet, ()>((), |buses, ()| buses)
                .map(|delivery| GamepadMessage::Ethernet(Box::new(delivery))),
        ])
        .map(PanelMenusMessage::from)
    }

    pub fn update(&mut self, message: GamepadMessage, bindings: &GamepadBindingsConfig) -> Action {
        match message {
            GamepadMessage::Input(GamepadInput::Roster(controllers)) => {
                self.controller_discovery = ControllerDiscovery::Watching;
                self.receive_roster(controllers);
                Action::Idle
            }
            GamepadMessage::Input(GamepadInput::DiscoveryFailed(discovery_failure)) => {
                self.controller_discovery = ControllerDiscovery::Failed(discovery_failure);
                Action::Idle
            }
            GamepadMessage::DrivingControllersLoaded(driving_controllers) => {
                self.compositor_driving_controllers = driving_controllers;
                Action::Idle
            }
            GamepadMessage::Input(GamepadInput::ReportTiming { slot, timing }) => {
                self.report_timings.insert(slot, timing);
                Action::Idle
            }
            GamepadMessage::Input(GamepadInput::Button { slot, button, edge }) => {
                self.receive_button(slot, button, edge, bindings)
            }
            GamepadMessage::Input(GamepadInput::StickFlick {
                slot,
                stick,
                direction,
            }) => bindings
                .navigation
                .flick_action(stick, direction)
                .filter(|_| self.controller_custody(slot) == ControllerCustody::Compositor)
                .map_or(Action::Idle, |action| {
                    Action::Compositor(CompositorRequest::from(action))
                }),
            GamepadMessage::KernelErrors(kernel_errors) => {
                self.kernel_errors = kernel_errors;
                Action::Idle
            }
            GamepadMessage::Wifi(delivery) => {
                self.receive_wifi_delivery(*delivery);
                Action::Idle
            }
            GamepadMessage::Ethernet(delivery) => {
                self.receive_ethernet_delivery(*delivery);
                Action::Idle
            }
        }
    }

    pub fn interact(&mut self, interaction: GamepadInteraction) -> Action {
        match interaction {
            GamepadInteraction::DisconnectBluetooth { slot } => self
                .bluetooth_address(slot)
                .map_or(Action::Idle, |hardware_address| {
                    Action::DisconnectBluetooth {
                        hardware_address: hardware_address.to_owned(),
                    }
                }),
            GamepadInteraction::ToggleCompositorDriving { slot } => {
                let Some(key) = self.physical_link(slot).map(controller_custody_key) else {
                    return Action::Idle;
                };
                let key = key.to_owned();
                if !self.compositor_driving_controllers.remove(&key) {
                    self.compositor_driving_controllers.insert(key);
                }
                Action::SaveDrivingControllers(self.compositor_driving_controllers.clone())
            }
        }
    }

    fn receive_roster(&mut self, controllers: Vec<ConnectedGamepad>) {
        let connected = |slot: &usize| controllers.iter().any(|gamepad| gamepad.slot == *slot);
        self.report_timings.retain(|slot, _| connected(slot));
        self.controllers = controllers;
    }

    fn receive_button(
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

    fn physical_controllers(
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

    fn bluetooth_address(&self, slot: usize) -> Option<&str> {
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

#[derive(Clone, Copy)]
pub struct ControllerGroupNode<'model> {
    pub gamepad_group: &'model GamepadGroup,
    pub gamepad: &'model ConnectedGamepad,
    pub link: &'model PhysicalGamepadLink,
    pub bindings: &'model GamepadBindingsConfig,
    pub position: usize,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> ControllerGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::Gamepad,
            controller_custody_key(self.link).to_owned(),
        )
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::numbered_namesakes(
            self.gamepad_group
                .controllers_in_player_order()
                .iter()
                .map(|(gamepad, _)| gamepad.name.clone()),
        )
        .into_iter()
        .nth(self.position)
        .expect("every listed controller has a group title")
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.gamepad_group
                .connected_controller_row(self.gamepad, self.link, self.bindings)
                .with_headline_glyph(Phosphor::Joystick(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for ControllerGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let gamepad_group = self.gamepad_group;
        let gamepad = self.gamepad;
        let link = self.link;
        let slot = gamepad.slot;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        [gamepad_group.connected_controller_row(gamepad, link, group.bindings)]
            .into_iter()
            .map(|indicator| {
                Box::new(ConnectedControllerRow { group, indicator }) as BoxedNode<'model>
            })
            .chain(
                [gamepad_group.compositor_driving_row(slot)]
                    .into_iter()
                    .map(|indicator| {
                        Box::new(CompositorDrivingRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                gamepad_group
                    .controller_link_rows(slot, link, clock.wall)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ControllerLinkRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                SteamRadioIndicator::radio_rows(link)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(SteamRadioRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                ControllerBatteryIndicator::battery_rows(gamepad, link)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(ControllerBatteryRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                SteamFirmwareIndicator::firmware_rows(link)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(SteamFirmwareRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                UsbCableIndicator::cable_rows(slot, link)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(UsbCableRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: "controller link",
                },
                liveness: Liveness::Pinned,
                subscribe: GamepadGroup::link_row_sources,
            }) as BoxedNode<'model>])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

#[derive(Clone, Copy)]
pub struct ControllerDiscoveryNode<'model> {
    pub gamepad_group: &'model GamepadGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> ControllerDiscoveryNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(IndicatorGroupFamily::Gamepad, CONTROLLER_DISCOVERY_GROUP)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::Named(
            self.gamepad_group
                .controller_discovery_failure_indicator()
                .expect("the discovery group is listed only while controller discovery is failing")
                .indicator()
                .indicator_name(),
        )
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.gamepad_group
                .controller_discovery_failure_indicator()
                .expect("the discovery group is listed only while controller discovery is failing")
                .indicator()
                .with_headline_glyph(Phosphor::Joystick(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for ControllerDiscoveryNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        group
            .gamepad_group
            .controller_discovery_failure_indicator()
            .map(ControllerDiscoveryFailureIndicator::indicator)
            .into_iter()
            .map(|indicator| {
                Box::new(ControllerDiscoveryRow { group, indicator }) as BoxedNode<'model>
            })
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl GamepadGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
        bindings: &'model GamepadBindingsConfig,
    ) -> Vec<BoxedNode<'model>> {
        let discovery_group = self.controller_discovery_failure_indicator().map(|_| {
            Box::new(ControllerDiscoveryNode {
                gamepad_group: self,
                config,
                node_states,
            }) as BoxedNode<'model>
        });
        self.controllers_in_player_order()
            .into_iter()
            .enumerate()
            .map(|(position, (gamepad, link))| {
                Box::new(ControllerGroupNode {
                    gamepad_group: self,
                    gamepad,
                    link,
                    bindings,
                    position,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .chain(discovery_group)
            .collect()
    }
}
