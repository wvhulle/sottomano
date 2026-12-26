use corredo::popovers::MenuRowLayout;
use gamepad_steer_nintendo::NINTENDO_USB_VENDOR;
use gamepad_steer_playstation::SONY_USB_VENDOR;
use gamepad_steer_proxy::{
    compositor_custody::ControllerCustody, connected_controllers::DeviceDiscovery,
    steer_bus::hand_over_controller,
};
use gamepad_steer_steam::STEAM_USB_VENDOR;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, CascadeGroup, DrawPlacement, NodeAction, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, source_subscription},
        clock::Clock,
    },
    hover_cards::{IndicatorKey, hover_card_body::shown_hover_card::HoverCard},
    indicator_group_key::NodeName,
    menu_handles::node_key::NodeKey,
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_address;
use sottomano_system_readings::gamepad_steer_properties::{
    CompositorControllersSource, ConnectedControllersSource, DeviceDiscoverySource,
    GamepadBindingsConfigSource, RadioSurroundingsSource,
};
use sottomano_toml_config::Config;

use super::{
    ControllerMessage, ControllerRowFromParent, DiscoveryMessage, GamepadGroup, GamepadMessage,
    GroupReconciling, SteerPropertyReading, compositor_driving::CompositorDrivingMessage,
    usb_cable::UsbCableMessage,
};

impl GamepadGroup {
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, GamepadMessage>> {
        let discovery = match self.gamepad_state.device_discovery() {
            DeviceDiscovery::Stopped => vec![
                CascadeGroup::with_rows_when_open(
                    self.discovery.state.key.clone(),
                    self.discovery.view(
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                        &self.gamepad_state.discovery,
                        (),
                    ),
                    open_submenus,
                    || {
                        self.discovery.rows_view(
                            config,
                            clock,
                            &self.gamepad_state.discovery,
                            layout,
                        )
                    },
                )
                .map(GamepadMessage::Discovery),
            ],
            DeviceDiscovery::Watching => Vec::new(),
        };
        self.gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|controller| {
                let input =
                    ControllerRowFromParent::controller_row_input(&self.gamepad_state, controller);
                self.playstation_controllers
                    .cascade_group(input, config, clock, layout, open_submenus)
                    .or_else(|| {
                        self.nintendo_controllers.cascade_group(
                            input,
                            config,
                            clock,
                            layout,
                            open_submenus,
                        )
                    })
                    .or_else(|| {
                        self.steam_controllers.cascade_group(
                            input,
                            config,
                            clock,
                            layout,
                            open_submenus,
                        )
                    })
                    .or_else(|| {
                        self.xbox_layout_controllers.cascade_group(
                            input,
                            config,
                            clock,
                            layout,
                            open_submenus,
                        )
                    })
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
        self.playstation_controllers.retain_connected(&custody_keys);
        self.nintendo_controllers.retain_connected(&custody_keys);
        self.steam_controllers.retain_connected(&custody_keys);
        self.xbox_layout_controllers.retain_connected(&custody_keys);
        NodeAction::Batch(
            ordered
                .into_iter()
                .zip(names)
                .map(|(controller, name)| match controller.gamepad.vendor_id {
                    SONY_USB_VENDOR => self.playstation_controllers.reconciled_group(
                        controller,
                        name,
                        &self.stored,
                        config,
                        clock,
                    ),
                    NINTENDO_USB_VENDOR => self.nintendo_controllers.reconciled_group(
                        controller,
                        name,
                        &self.stored,
                        config,
                        clock,
                    ),
                    STEAM_USB_VENDOR => self.steam_controllers.reconciled_group(
                        controller,
                        name,
                        &self.stored,
                        config,
                        clock,
                    ),
                    _ => self.xbox_layout_controllers.reconciled_group(
                        controller,
                        name,
                        &self.stored,
                        config,
                        clock,
                    ),
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> Option<HoverCard> {
        if self.gamepad_state.device_discovery() == DeviceDiscovery::Stopped
            && key.group == self.discovery.state.key
        {
            return Some(self.discovery.failure_row.hover_card(
                config,
                clock,
                &self.gamepad_state.discovery,
                &self.discovery.state,
            ));
        }
        self.gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .find_map(|controller| {
                let input =
                    ControllerRowFromParent::controller_row_input(&self.gamepad_state, controller);
                self.playstation_controllers
                    .group_card(input, key, config, clock)
                    .or_else(|| {
                        self.nintendo_controllers
                            .group_card(input, key, config, clock)
                    })
                    .or_else(|| self.steam_controllers.group_card(input, key, config, clock))
                    .or_else(|| {
                        self.xbox_layout_controllers
                            .group_card(input, key, config, clock)
                    })
            })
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
        let discovery = match self.gamepad_state.device_discovery() {
            DeviceDiscovery::Stopped => vec![
                self.discovery
                    .view(config, clock, placement, &self.gamepad_state.discovery, ())
                    .map(GamepadMessage::Discovery),
            ],
            DeviceDiscovery::Watching => Vec::new(),
        };
        let controller_groups: Vec<Element<'node, GamepadMessage>> = self
            .gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|controller| {
                let input =
                    ControllerRowFromParent::controller_row_input(&self.gamepad_state, controller);
                self.playstation_controllers
                    .group_view(input, config, clock, placement)
                    .or_else(|| {
                        self.nintendo_controllers
                            .group_view(input, config, clock, placement)
                    })
                    .or_else(|| {
                        self.steam_controllers
                            .group_view(input, config, clock, placement)
                    })
                    .or_else(|| {
                        self.xbox_layout_controllers
                            .group_view(input, config, clock, placement)
                    })
            })
            .chain(discovery)
            .collect();
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(controller_groups)
                    .align_y(Alignment::Center)
                    .into()
            }
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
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
            GamepadMessage::SteerProperty(reading) => {
                match self.gamepad_state.receive_property(reading, clock) {
                    GroupReconciling::Needed => self.reconciled_groups(config, clock),
                    GroupReconciling::Unneeded => NodeAction::None,
                }
            }
            GamepadMessage::Controller(
                custody_key,
                ControllerMessage::CompositorDriving(CompositorDrivingMessage::Toggle),
            ) => {
                let BusLink::Connected(session_bus) = &self.session_bus else {
                    return NodeAction::None;
                };
                let custody = match self.gamepad_state.compositor_controllers.get() {
                    Some(driving) if driving.custody_keys.contains(&custody_key) => {
                        ControllerCustody::HandedOver
                    }
                    Some(_) | None => ControllerCustody::Compositor,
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
                    .controllers
                    .get()
                    .and_then(|controllers| controllers.with_custody_key(&custody_key))
                    .and_then(|physical| physical.link.bluetooth_address())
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
            GamepadMessage::Controller(custody_key, message) => NodeAction::Batch(vec![
                self.playstation_controllers.routed_update(
                    custody_key.clone(),
                    message.clone(),
                    config,
                    clock,
                ),
                self.nintendo_controllers.routed_update(
                    custody_key.clone(),
                    message.clone(),
                    config,
                    clock,
                ),
                self.steam_controllers.routed_update(
                    custody_key.clone(),
                    message.clone(),
                    config,
                    clock,
                ),
                self.xbox_layout_controllers
                    .routed_update(custody_key, message, config, clock),
            ]),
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
                NodeAction::Batch(vec![
                    discovery,
                    self.playstation_controllers
                        .shared_update(&shared, config, clock),
                    self.nintendo_controllers
                        .shared_update(&shared, config, clock),
                    self.steam_controllers.shared_update(&shared, config, clock),
                    self.xbox_layout_controllers
                        .shared_update(&shared, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<GamepadMessage> {
        Subscription::batch([
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(ConnectedControllersSource { session_bus })
                })
                .map(|outcome| {
                    GamepadMessage::SteerProperty(SteerPropertyReading::Controllers(Box::new(
                        outcome,
                    )))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(GamepadBindingsConfigSource { session_bus })
                })
                .map(|outcome| {
                    GamepadMessage::SteerProperty(SteerPropertyReading::Bindings(Box::new(outcome)))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(CompositorControllersSource { session_bus })
                })
                .map(|outcome| {
                    GamepadMessage::SteerProperty(SteerPropertyReading::CompositorControllers(
                        Box::new(outcome),
                    ))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(DeviceDiscoverySource { session_bus })
                })
                .map(|outcome| {
                    GamepadMessage::SteerProperty(SteerPropertyReading::Discovery(Box::new(
                        outcome,
                    )))
                }),
            self.session_bus
                .subscription(|session_bus| {
                    source_subscription(RadioSurroundingsSource { session_bus })
                })
                .map(|outcome| {
                    GamepadMessage::SteerProperty(SteerPropertyReading::RadioSurroundings(
                        Box::new(outcome),
                    ))
                }),
        ])
    }
}
