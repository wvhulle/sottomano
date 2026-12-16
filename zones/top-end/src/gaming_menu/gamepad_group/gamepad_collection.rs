use corredo::popovers::MenuRowLayout;
use gamepad_steer_client::{
    gamepad_roster::{ControllerCustody, DeviceDiscovery},
    steer_bus::hand_over_controller,
};
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::node_tree::{
        BusLink, CardedNode, CascadeGroup, DrawPlacement, NodeAction, NodeStateMessage, PanelNode,
        RestoredStates,
    },
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, pushed_subscription},
        clock::Clock,
    },
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_identity::NodeName,
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_address;
use sottomano_toml_config::Config;

use super::{
    ControllerGroup, ControllerMessage, ControllerRowFromParent, DiscoveryMessage, GamepadGroup,
    GamepadMessage, NetworkLinkReadings, compositor_driving::CompositorDrivingMessage,
    controller_battery::ControllerBattery, usb_cable::UsbCableMessage,
};

impl GamepadGroup {
    pub fn cascade_groups<'node>(
        &'node self,
        network_links: NetworkLinkReadings<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, GamepadMessage>> {
        let discovery = match self.gamepad_state.device_discovery() {
            DeviceDiscovery::Stopped => vec![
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
            DeviceDiscovery::Watching => Vec::new(),
        };
        self.gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|controller| {
                let custody_key = controller.link.custody_key().to_owned();
                let group = self.controller_groups.get(&custody_key)?;
                let input = ControllerRowFromParent::controller_row_input(
                    network_links,
                    &self.gamepad_state,
                    controller,
                );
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

    fn reconciled_groups(&mut self, config: &Config, clock: Clock) -> NodeAction<GamepadMessage> {
        let ordered = self.gamepad_state.controllers_in_player_order();
        let custody_keys: Vec<String> = ordered
            .iter()
            .map(|controller| controller.link.custody_key().to_owned())
            .collect();
        let names = NodeName::numbered_namesakes(
            ordered
                .iter()
                .map(|controller| controller.gamepad.name.clone()),
        );
        self.controller_groups
            .retain(|custody_key, _| custody_keys.contains(custody_key));
        let actions = ordered
            .into_iter()
            .zip(names)
            .map(|(controller, name)| {
                let custody_key = controller.link.custody_key().to_owned();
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
                let raised =
                    match ControllerBattery::shown_battery(controller.gamepad, controller.link) {
                        Some(battery) => self.controller_groups.get(&custody_key).map_or(
                            NodeAction::None,
                            |group| {
                                group
                                    .battery
                                    .state
                                    .raised(
                                        &battery.alert(),
                                        &group.battery.name(),
                                        config,
                                        clock,
                                        &group.state,
                                    )
                                    .map(ControllerMessage::Battery)
                            },
                        ),
                        None => NodeAction::None,
                    };
                NodeAction::Batch(vec![created, raised])
                    .map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
            })
            .collect();
        NodeAction::Batch(actions)
    }

    #[must_use]
    pub fn card(
        &self,
        network_links: NetworkLinkReadings<'_>,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        let row = NodeName::Named(key.name.clone());
        if self.gamepad_state.device_discovery() == DeviceDiscovery::Stopped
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
            .find_map(|controller| {
                let group = self.controller_groups.get(controller.link.custody_key())?;
                (group.state.identity == key.group).then(|| {
                    group.card(
                        config,
                        clock,
                        ControllerRowFromParent::controller_row_input(
                            network_links,
                            &self.gamepad_state,
                            controller,
                        ),
                        &row,
                    )
                })
            })
            .unwrap_or_default()
    }
}

impl PanelNode for GamepadGroup {
    type Message = GamepadMessage;
    type FromParent<'parent> = NetworkLinkReadings<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        network_links: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GamepadMessage> {
        let discovery = match self.gamepad_state.device_discovery() {
            DeviceDiscovery::Stopped => vec![
                self.discovery
                    .view(config, clock, placement, &self.gamepad_state.roster, ())
                    .map(GamepadMessage::Discovery),
            ],
            DeviceDiscovery::Watching => Vec::new(),
        };
        let controller_groups: Vec<Element<'node, GamepadMessage>> = self
            .gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|controller| {
                let custody_key = controller.link.custody_key().to_owned();
                let group = self.controller_groups.get(&custody_key)?;
                Some(
                    group
                        .view(
                            config,
                            clock,
                            placement,
                            ControllerRowFromParent::controller_row_input(
                                network_links,
                                &self.gamepad_state,
                                controller,
                            ),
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
        match message {
            GamepadMessage::Roster(outcome) => {
                self.gamepad_state.roster.receive_pushed((*outcome).clone());
                match *outcome {
                    Ok(_) => self.reconciled_groups(config, clock),
                    Err(_) => NodeAction::None,
                }
            }
            GamepadMessage::Controller(
                custody_key,
                ControllerMessage::CompositorDriving(CompositorDrivingMessage::Toggle),
            ) => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let custody = match self
                    .gamepad_state
                    .roster
                    .get()
                    .map(|roster| roster.compositor_driving_controllers.contains(&custody_key))
                {
                    Some(true) => ControllerCustody::HandedOver,
                    Some(false) | None => ControllerCustody::Compositor,
                };
                let session = session_bus.connection.clone();
                logged_failure_task("hand over gamepad".to_owned(), async move {
                    hand_over_controller(&session, &custody_key, custody).await
                })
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
                            .find(|(_, link)| link.custody_key() == custody_key)
                            .and_then(|(gamepad, _)| roster.bluetooth_address(gamepad.slot))
                    })
                    .map(str::to_owned)
                else {
                    return NodeAction::None;
                };
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    "disconnect Bluetooth controller".to_owned(),
                    disconnect_bluetooth_address(system_bus.clone(), hardware_address),
                )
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
                self.session_bus.adopt(&shared);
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
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<GamepadMessage> {
        self.session_bus
            .subscription(pushed_subscription::<GamepadRoster>)
            .map(|outcome| GamepadMessage::Roster(Box::new(outcome)))
    }
}
