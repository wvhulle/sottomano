use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row},
};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BusLink, CardedNode, CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage,
        PanelNode, RestoredStates,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    hover_cards::{IndicatorKey, hover_card_body::hover_card_source_delivery::HoverCard},
    indicator_group_identity::NodeName,
};
use sottomano_system_commands::{
    network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_address,
    voice_dictation_input::notulist_dictation_commands::send_dictation_command,
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        evdev_gamepad_devices::gamepad_node_discovery::BluetoothAliasBus,
        gamepad_input_machine::GamepadInput, gamepad_input_stream::gamepad_inputs,
    },
    network_connectivity::{ethernet_connection::Ethernet, wifi_connection::Wifi},
    systemd_units_journal::journal_device_kernel_errors::device_kernel_error_windows,
};
use sottomano_toml_config::Config;

use super::{
    Action, ControllerGroup, ControllerMessage, ControllerRowFromParent, DiscoveryMessage,
    GamepadGroup, GamepadMessage, compositor_driving::CompositorDrivingMessage,
    controller_battery::ControllerBattery, controller_custody_key,
    controller_discovery_failure::ControllerDiscovery, sqlite_desktop_driving_controllers,
    usb_cable::UsbCableMessage,
};

impl GamepadGroup {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, GamepadMessage>> {
        let discovery = match &self.readings.controller_discovery {
            ControllerDiscovery::Failed(failure) => vec![
                CascadeGroup {
                    identity: self.discovery.state.identity.clone(),
                    header: self.discovery.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        failure,
                        (),
                    ),
                    rows: self.discovery.rows_view(config, clock, failure, layout),
                }
                .map(GamepadMessage::Discovery),
            ],
            ControllerDiscovery::Watching => Vec::new(),
        };
        self.readings
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|(gamepad, link)| {
                let custody_key = controller_custody_key(link).to_owned();
                let group = self.controller_groups.get(&custody_key)?;
                let input = ControllerRowFromParent {
                    readings: &self.readings,
                    gamepad,
                    link,
                };
                Some(
                    CascadeGroup {
                        identity: group.state.identity.clone(),
                        header: group.view(
                            config,
                            clock,
                            DrawPlacement::MenuHeader(layout),
                            input,
                            (),
                        ),
                        rows: group.rows_view(config, clock, input, layout),
                    }
                    .map(move |message| GamepadMessage::Controller(custody_key.clone(), message)),
                )
            })
            .chain(discovery)
            .collect()
    }

    pub fn load() -> Task<GamepadMessage> {
        Task::perform(
            sqlite_desktop_driving_controllers::load(),
            GamepadMessage::DrivingControllersLoaded,
        )
    }

    fn reconciled_groups(&mut self, config: &Config, clock: Clock) -> NodeAction<GamepadMessage> {
        let ordered = self.readings.controllers_in_player_order();
        let custody_keys: Vec<String> = ordered
            .iter()
            .map(|(_, link)| controller_custody_key(link).to_owned())
            .collect();
        let names =
            NodeName::numbered_namesakes(ordered.iter().map(|(gamepad, _)| gamepad.name.clone()));
        self.controller_groups
            .retain(|custody_key, _| custody_keys.contains(custody_key));
        let actions = ordered
            .into_iter()
            .zip(names)
            .map(|((gamepad, link), name)| {
                let custody_key = controller_custody_key(link).to_owned();
                let created = if let Some(group) = self.controller_groups.get_mut(&custody_key) {
                    group.name = name;
                    NodeAction::None
                } else {
                    let mut group = ControllerGroup::new(custody_key.clone(), name);
                    let restored = match &self.stored {
                        RestoredStates::Restored(stored) => group.update(
                            ControllerMessage::State(NodeStateMessage::Restore(stored.clone())),
                            config,
                            clock,
                            (),
                        ),
                        RestoredStates::Unrestored => NodeAction::None,
                    };
                    self.controller_groups.insert(custody_key.clone(), group);
                    restored
                };
                let raised = match ControllerBattery::shown_battery(gamepad, link) {
                    Some(battery) => {
                        self.controller_groups
                            .get(&custody_key)
                            .map_or(NodeAction::None, |group| {
                                group
                                    .battery
                                    .state
                                    .raised(
                                        battery.alert(),
                                        &group.battery.name(),
                                        config,
                                        clock,
                                        &group.state,
                                    )
                                    .map(ControllerMessage::Battery)
                            })
                    }
                    None => NodeAction::None,
                };
                NodeAction::Batch(vec![created, raised])
                    .map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
            })
            .collect();
        NodeAction::Batch(actions)
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        if let ControllerDiscovery::Failed(failure) = &self.readings.controller_discovery
            && key.group == self.discovery.state.identity
        {
            return Some(self.discovery.failure_row.hover_card(
                config,
                clock,
                failure,
                &self.discovery.state,
            ));
        }
        self.readings
            .controllers_in_player_order()
            .into_iter()
            .find_map(|(gamepad, link)| {
                let group = self.controller_groups.get(controller_custody_key(link))?;
                (group.state.identity == key.group).then(|| {
                    group.card(
                        config,
                        clock,
                        ControllerRowFromParent {
                            readings: &self.readings,
                            gamepad,
                            link,
                        },
                        &row,
                    )
                })
            })
            .unwrap_or_default()
    }
}

impl PanelNode for GamepadGroup {
    type Message = GamepadMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GamepadMessage> {
        let discovery = match &self.readings.controller_discovery {
            ControllerDiscovery::Failed(failure) => vec![
                self.discovery
                    .view(config, clock, placement, failure, ())
                    .map(GamepadMessage::Discovery),
            ],
            ControllerDiscovery::Watching => Vec::new(),
        };
        let controller_groups: Vec<Element<'node, GamepadMessage>> = self
            .readings
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|(gamepad, link)| {
                let custody_key = controller_custody_key(link).to_owned();
                let group = self.controller_groups.get(&custody_key)?;
                Some(
                    group
                        .view(
                            config,
                            clock,
                            placement,
                            ControllerRowFromParent {
                                readings: &self.readings,
                                gamepad,
                                link,
                            },
                            (),
                        )
                        .map(move |message| {
                            GamepadMessage::Controller(custody_key.clone(), message)
                        }),
                )
            })
            .chain(discovery)
            .collect();
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(controller_groups)
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::MenuRow(_) | DrawPlacement::MenuHeader(_) => {
                Column::with_children(controller_groups).into()
            }
        }
    }

    fn update(
        &mut self,
        message: GamepadMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<GamepadMessage> {
        let bindings = &config.panel_menus.gaming.gamepad;
        match message {
            GamepadMessage::Input(GamepadInput::Roster(controllers)) => {
                self.readings.controller_discovery = ControllerDiscovery::Watching;
                self.readings.roster.receive(controllers);
                self.reconciled_groups(config, clock)
            }
            GamepadMessage::Input(GamepadInput::DiscoveryFailed(discovery_failure)) => {
                self.readings.controller_discovery = ControllerDiscovery::Failed(discovery_failure);
                NodeAction::None
            }
            GamepadMessage::Input(GamepadInput::ReportTiming { slot, timing }) => {
                self.readings.roster.report_timings.insert(slot, timing);
                NodeAction::None
            }
            GamepadMessage::Input(input) => match self.readings.input_action(&input, bindings) {
                Action::Dictation(command) => logged_failure_task(
                    format!("notulist {command:?}"),
                    send_dictation_command(command),
                )
                .into(),
                Action::Compositor(request) => NodeAction::Shell(ShellRequest::Compositor(request)),
                Action::Idle => NodeAction::None,
            },
            GamepadMessage::DrivingControllersLoaded(driving_controllers) => {
                self.readings.compositor_driving_controllers = driving_controllers;
                NodeAction::None
            }
            GamepadMessage::KernelErrors(kernel_errors) => {
                self.readings.kernel_errors = kernel_errors;
                NodeAction::None
            }
            GamepadMessage::Wifi(delivery) => {
                self.readings.receive_wifi_delivery(*delivery);
                NodeAction::None
            }
            GamepadMessage::Ethernet(delivery) => {
                self.readings.receive_ethernet_delivery(*delivery);
                NodeAction::None
            }
            GamepadMessage::Controller(
                custody_key,
                ControllerMessage::CompositorDriving(CompositorDrivingMessage::Toggle),
            ) => {
                let driving = &mut self.readings.compositor_driving_controllers;
                if !driving.remove(&custody_key) {
                    driving.insert(custody_key);
                }
                logged_failure_task(
                    "save gamepad compositor control".to_owned(),
                    sqlite_desktop_driving_controllers::save(driving.clone()),
                )
                .into()
            }
            GamepadMessage::Controller(
                custody_key,
                ControllerMessage::UsbCable(UsbCableMessage::DisconnectBluetooth),
            ) => {
                let Some(hardware_address) = self
                    .readings
                    .roster
                    .physical_controllers()
                    .find(|(_, link)| controller_custody_key(link) == custody_key)
                    .and_then(|(gamepad, _)| self.readings.roster.bluetooth_address(gamepad.slot))
                    .map(str::to_owned)
                else {
                    return NodeAction::None;
                };
                logged_failure_task("disconnect Bluetooth controller".to_owned(), async move {
                    disconnect_bluetooth_address(hardware_address).await
                })
                .into()
            }
            GamepadMessage::Controller(custody_key, message) => {
                let Some(group) = self.controller_groups.get_mut(&custody_key) else {
                    return NodeAction::None;
                };
                group
                    .update(message, config, clock, ())
                    .map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
            }
            GamepadMessage::Discovery(message) => self
                .discovery
                .update(message, config, clock, ())
                .map(GamepadMessage::Discovery),
            GamepadMessage::Shared(shared) => {
                self.system_bus.adopt(&shared);

                self.stored.update(&shared);
                let discovery = self
                    .discovery
                    .update(DiscoveryMessage::State(shared.clone()), config, clock, ())
                    .map(GamepadMessage::Discovery);
                let groups = self
                    .controller_groups
                    .iter_mut()
                    .map(|(custody_key, group)| {
                        let custody_key = custody_key.clone();
                        group
                            .update(ControllerMessage::State(shared.clone()), config, clock, ())
                            .map(move |message| {
                                GamepadMessage::Controller(custody_key.clone(), message)
                            })
                    })
                    .collect();
                NodeAction::Batch(vec![discovery, NodeAction::Batch(groups)])
            }
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<GamepadMessage> {
        let link_cards_open = self
            .controller_groups
            .values()
            .any(|group| group.state.liveness() == Liveness::Open);
        let link_sources = if link_cards_open {
            Subscription::batch([
                self.system_bus
                    .snapshot_subscription::<Wifi>(|bus| bus)
                    .map(|delivery| GamepadMessage::Wifi(Box::new(delivery))),
                self.system_bus
                    .snapshot_subscription::<Ethernet>(|bus| bus)
                    .map(|delivery| GamepadMessage::Ethernet(Box::new(delivery))),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            Subscription::run_with(
                self.readings.stream_settings(
                    &config.panel_menus.gaming.gamepad,
                    match &self.system_bus {
                        BusLink::Connected(system_bus) => {
                            BluetoothAliasBus::Connected(system_bus.clone())
                        }
                        BusLink::Disconnected => BluetoothAliasBus::Disconnected,
                    },
                ),
                |settings| gamepad_inputs(settings.clone()),
            )
            .map(GamepadMessage::Input),
            Subscription::run(device_kernel_error_windows).map(GamepadMessage::KernelErrors),
            link_sources,
        ])
    }
}
