use corredo::popovers::MenuRowLayout;
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Column, Row},
};
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::node_tree::{
        BusLink, CardedNode, CascadeGroup, DrawPlacement, Liveness, NodeAction, NodeStateMessage,
        PanelNode, RestoredStates,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, pushed_subscription},
        clock::Clock,
    },
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_identity::NodeName,
};
use sottomano_system_commands::{
    network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_address,
    voice_dictation_input::notulist_dictation_commands::send_dictation_command,
};
use sottomano_system_readings::{
    gamepad_controller_input::{
        evdev_gamepad_devices::gamepad_node_discovery::BluetoothAliasBus,
        gamepad_input_machine::GamepadInput,
    },
    network_connectivity::{ethernet_connection::Ethernet, wifi_connection::Wifi},
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrors,
};
use sottomano_toml_config::{
    Config, panel_menus::gaming_menu::gamepad_bindings::GamepadBindingsConfig,
};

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
        let discovery = match &self.gamepad_state.controller_discovery {
            ControllerDiscovery::Failed(_) => vec![
                CascadeGroup {
                    identity: self.discovery.state.identity.clone(),
                    header: self.discovery.view(
                        config,
                        clock,
                        DrawPlacement::MenuHeader(layout),
                        &self.gamepad_state.roster,
                        (),
                    ),
                    rows: self.discovery.rows_view(
                        config,
                        clock,
                        &self.gamepad_state.roster,
                        layout,
                    ),
                }
                .map(GamepadMessage::Discovery),
            ],
            ControllerDiscovery::Watching => Vec::new(),
        };
        self.gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|(gamepad, link)| {
                let custody_key = controller_custody_key(link).to_owned();
                let group = self.controller_groups.get(&custody_key)?;
                let input = ControllerRowFromParent {
                    gamepad_state: &self.gamepad_state,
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
        let ordered = self.gamepad_state.controllers_in_player_order();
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
        if let ControllerDiscovery::Failed(_) = &self.gamepad_state.controller_discovery
            && key.group == self.discovery.state.identity
        {
            return Some(self.discovery.failure_row.hover_card(
                config,
                clock,
                &self.gamepad_state.roster,
                &self.discovery.state,
            ));
        }
        self.gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .find_map(|(gamepad, link)| {
                let group = self.controller_groups.get(controller_custody_key(link))?;
                (group.state.identity == key.group).then(|| {
                    group.card(
                        config,
                        clock,
                        ControllerRowFromParent {
                            gamepad_state: &self.gamepad_state,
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

impl GamepadGroup {
    fn input_action_taken(
        &self,
        input: &GamepadInput,
        bindings: &GamepadBindingsConfig,
    ) -> NodeAction<GamepadMessage> {
        match self.gamepad_state.input_action(input, bindings) {
            Action::Dictation(command) => logged_failure_task(
                format!("notulist {command:?}"),
                send_dictation_command(command),
            )
            .into(),
            Action::Compositor(request) => NodeAction::Shell(ShellRequest::Compositor(request)),
            Action::Idle => NodeAction::None,
        }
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
        let discovery = match &self.gamepad_state.controller_discovery {
            ControllerDiscovery::Failed(_) => vec![
                self.discovery
                    .view(config, clock, placement, &self.gamepad_state.roster, ())
                    .map(GamepadMessage::Discovery),
            ],
            ControllerDiscovery::Watching => Vec::new(),
        };
        let controller_groups: Vec<Element<'node, GamepadMessage>> = self
            .gamepad_state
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
                                gamepad_state: &self.gamepad_state,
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
            GamepadMessage::Roster(outcome) => {
                self.gamepad_state.roster.receive_pushed((*outcome).clone());
                match *outcome {
                    Err(discovery_failure) => {
                        self.gamepad_state.controller_discovery =
                            ControllerDiscovery::Failed(discovery_failure);
                        NodeAction::None
                    }
                    Ok(roster) => match &roster.latest_input {
                        GamepadInput::Roster(_) => {
                            self.gamepad_state.controller_discovery = ControllerDiscovery::Watching;
                            self.reconciled_groups(config, clock)
                        }
                        GamepadInput::DiscoveryFailed(_) | GamepadInput::ReportTiming { .. } => {
                            NodeAction::None
                        }
                        input @ (GamepadInput::Button { .. } | GamepadInput::StickFlick { .. }) => {
                            self.input_action_taken(input, bindings)
                        }
                    },
                }
            }
            GamepadMessage::DrivingControllersLoaded(driving_controllers) => {
                self.gamepad_state.compositor_driving_controllers = driving_controllers;
                NodeAction::None
            }
            GamepadMessage::KernelErrors(outcome) => {
                self.gamepad_state.kernel_errors.receive_pushed(outcome);
                NodeAction::None
            }
            GamepadMessage::Wifi(delivery) => {
                self.gamepad_state.wifi.receive_pushed((*delivery).clone());
                self.gamepad_state.receive_wifi_delivery(*delivery);
                NodeAction::None
            }
            GamepadMessage::Ethernet(delivery) => {
                self.gamepad_state
                    .ethernet
                    .receive_pushed((*delivery).clone());
                self.gamepad_state.receive_ethernet_delivery(*delivery);
                NodeAction::None
            }
            GamepadMessage::Controller(
                custody_key,
                ControllerMessage::CompositorDriving(CompositorDrivingMessage::Toggle),
            ) => {
                let driving = &mut self.gamepad_state.compositor_driving_controllers;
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
                    .gamepad_state
                    .roster
                    .get()
                    .and_then(|roster| {
                        roster
                            .physical_controllers()
                            .find(|(_, link)| controller_custody_key(link) == custody_key)
                            .and_then(|(gamepad, _)| roster.bluetooth_address(gamepad.slot))
                    })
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
                    .subscription(pushed_subscription::<Wifi>)
                    .map(|delivery| GamepadMessage::Wifi(Box::new(delivery))),
                self.system_bus
                    .subscription(pushed_subscription::<Ethernet>)
                    .map(|delivery| GamepadMessage::Ethernet(Box::new(delivery))),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            pushed_subscription::<GamepadRoster>(self.gamepad_state.stream_settings(
                &config.panel_menus.gaming.gamepad,
                match &self.system_bus {
                    BusLink::Connected(system_bus) => {
                        BluetoothAliasBus::Connected(system_bus.clone())
                    }
                    BusLink::Disconnected => BluetoothAliasBus::Disconnected,
                },
            ))
            .map(|outcome| GamepadMessage::Roster(Box::new(outcome))),
            pushed_subscription::<DeviceKernelErrors>(()).map(GamepadMessage::KernelErrors),
            link_sources,
        ])
    }
}
