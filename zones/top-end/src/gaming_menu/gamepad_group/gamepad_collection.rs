use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::MenuRowLayout;
use gamepad_steer_nintendo::{NINTENDO_USB_VENDOR, Nintendo};
use gamepad_steer_playstation::{PlayStation, SONY_USB_VENDOR};
use gamepad_steer_proxy::{
    compositor_custody::ControllerCustody, connected_controllers::DeviceDiscovery,
    steer_bus::hand_over_controller,
};
use gamepad_steer_steam::{STEAM_USB_VENDOR, SteamController};
use gamepad_steer_xbox::Xbox;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, CascadeGroup, ChildEvent, DrawPlacement, KeyedChildEvent, NodeAction,
    NodeStateMessage, RestoredStates, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{logged_failure_task, source_subscription},
        clock::Clock,
    },
    hover_cards::IndicatorKey,
    indicator_group_key::{IndicatorGroupFamily, NodeName},
    menu_handles::node_key::NodeKey,
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_address;
use sottomano_system_readings::gamepad_steer_properties::{
    CompositorControllersSource, ConnectedControllersSource, DeviceDiscoverySource,
    GamepadBindingsConfigSource, RadioSurroundingsSource,
};
use sottomano_toml_config::Config;

use super::{
    ControllerGroup, ControllerIndicatorMessage, ControllerInput, ControllerMessage,
    DiscoveryMessage, GamepadGroup, GamepadMessage, GroupReconciling, SteerPropertyReading,
};

struct ShownControllerGroup<'node> {
    input: ControllerInput<'node>,
    group: &'node ControllerGroup,
}

fn controller_action(
    custody_key: String,
    action: NodeAction<ControllerMessage>,
) -> NodeAction<GamepadMessage> {
    action.map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
}

impl Index<String> for GamepadGroup {
    type Output = ControllerGroup;

    fn index(&self, custody_key: String) -> &Self::Output {
        &self.controllers[&custody_key]
    }
}

impl Display for GamepadGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Gamepad.title())
    }
}

impl PanelNode for GamepadGroup {
    type ChildKey = String;
    type Child = ControllerGroup;
    type ChildMessage = ControllerMessage;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = GamepadMessage;

    fn child_keys(&self) -> impl Iterator<Item = String> {
        self.controllers.keys().cloned()
    }
}

impl GamepadGroup {
    fn shown_controllers(&self) -> impl Iterator<Item = ShownControllerGroup<'_>> {
        self.gamepad_state
            .controllers_in_player_order()
            .into_iter()
            .filter_map(|input| {
                let group = self.controllers.get(input.link.custody_key())?;
                Some(ShownControllerGroup { input, group })
            })
    }

    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, GamepadMessage>> {
        let discovery_reading = &self.gamepad_state.discovery;
        let discovery = match self.gamepad_state.device_discovery() {
            DeviceDiscovery::Stopped => vec![
                CascadeGroup::with_rows_when_open(
                    self.discovery.state.key.clone(),
                    self.discovery.view(
                        discovery_reading,
                        config,
                        clock,
                        DrawPlacement::GroupRow(layout),
                    ),
                    open_submenus,
                    || {
                        self.discovery
                            .rows_view(discovery_reading, config, clock, layout)
                    },
                )
                .map(GamepadMessage::Discovery),
            ],
            DeviceDiscovery::Watching => Vec::new(),
        };
        self.shown_controllers()
            .map(|ShownControllerGroup { input, group }| {
                let custody_key = input.link.custody_key().to_owned();
                CascadeGroup::with_rows_when_open(
                    group.state.key.clone(),
                    group.view(input, config, clock, DrawPlacement::GroupRow(layout)),
                    open_submenus,
                    || group.rows_view(input, config, clock, layout),
                )
                .map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
            })
            .chain(discovery)
            .collect()
    }

    fn reconciled_groups(&mut self) -> NodeAction<GamepadMessage> {
        let ordered = self.gamepad_state.controllers_in_player_order();
        let names = NodeName::numbered_namesakes(
            ordered
                .iter()
                .map(|controller| controller.gamepad.name.clone()),
        );
        self.controllers.retain(|custody_key, _group| {
            ordered
                .iter()
                .any(|controller| controller.link.custody_key() == custody_key)
        });
        ordered
            .into_iter()
            .zip(names)
            .map(|(controller, name)| {
                let custody_key = controller.link.custody_key().to_owned();
                if let Some(group) = self.controllers.get_mut(&custody_key) {
                    group.name = name;
                    return NodeAction::None;
                }
                let mut group = match controller.gamepad.vendor_id {
                    SONY_USB_VENDOR => ControllerGroup::new(custody_key.clone(), name, PlayStation),
                    NINTENDO_USB_VENDOR => {
                        ControllerGroup::new(custody_key.clone(), name, Nintendo)
                    }
                    STEAM_USB_VENDOR => {
                        ControllerGroup::new(custody_key.clone(), name, SteamController)
                    }
                    _ => ControllerGroup::new(custody_key.clone(), name, Xbox),
                };
                let restored = match &self.stored {
                    RestoredStates::Restored(stored) => group.update(ControllerMessage::State(
                        NodeStateMessage::Restore(stored.clone()),
                    )),
                    RestoredStates::Unrestored => NodeAction::None,
                };
                self.controllers.insert(custody_key.clone(), group);
                controller_action(custody_key, restored)
            })
            .collect()
    }

    #[must_use]
    pub fn card(&self, key: &IndicatorKey, config: &Config, clock: Clock) -> CardOffer {
        if self.gamepad_state.device_discovery() == DeviceDiscovery::Stopped
            && key.group == self.discovery.state.key
        {
            return self
                .discovery
                .card(&self.gamepad_state.discovery, config, clock);
        }
        match self
            .shown_controllers()
            .find(|shown| shown.group.state.key == key.group)
        {
            Some(ShownControllerGroup { input, group }) => {
                group.card(&NodeName::Named(key.name.clone()), input, config, clock)
            }
            None => CardOffer::NoCard,
        }
    }

    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, GamepadMessage> {
        let discovery = match self.gamepad_state.device_discovery() {
            DeviceDiscovery::Stopped => vec![
                self.discovery
                    .view(&self.gamepad_state.discovery, config, clock, placement)
                    .map(GamepadMessage::Discovery),
            ],
            DeviceDiscovery::Watching => Vec::new(),
        };
        let groups = self
            .shown_controllers()
            .map(|ShownControllerGroup { input, group }| {
                let custody_key = input.link.custody_key().to_owned();
                group
                    .view(input, config, clock, placement)
                    .map(move |message| GamepadMessage::Controller(custody_key.clone(), message))
            })
            .chain(discovery);
        match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                Row::with_children(groups).align_y(Alignment::Center).into()
            }
            DrawPlacement::IndicatorRow(_) | DrawPlacement::GroupRow(_) => {
                Column::with_children(groups).into()
            }
        }
    }

    fn pressed(
        &self,
        custody_key: String,
        press: ControllerIndicatorMessage,
    ) -> NodeAction<GamepadMessage> {
        match press {
            ControllerIndicatorMessage::ToggleCompositorDriving => {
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
            ControllerIndicatorMessage::DisconnectBluetooth => {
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
        }
    }

    pub fn update(&mut self, message: GamepadMessage, clock: Clock) -> NodeAction<GamepadMessage> {
        match message {
            GamepadMessage::SteerProperty(reading) => {
                match self.gamepad_state.receive_property(reading, clock) {
                    GroupReconciling::Needed => self.reconciled_groups(),
                    GroupReconciling::Unneeded => NodeAction::None,
                }
            }
            GamepadMessage::Controller(
                custody_key,
                ControllerMessage::Indicator(KeyedChildEvent {
                    event: ChildEvent::Node(press),
                    ..
                }),
            ) => self.pressed(custody_key, press),
            GamepadMessage::Controller(custody_key, message) => {
                match self.controllers.get_mut(&custody_key) {
                    Some(group) => controller_action(custody_key, group.update(message)),
                    None => NodeAction::None,
                }
            }
            GamepadMessage::Discovery(message) => self
                .discovery
                .update(message)
                .map(GamepadMessage::Discovery),
            GamepadMessage::Shared(shared) => {
                self.session_bus.adopt(&shared);
                self.system_bus.adopt(&shared);
                self.stored.update(&shared);
                let discovery = self
                    .discovery
                    .update(DiscoveryMessage::State(shared.clone()))
                    .map(GamepadMessage::Discovery);
                self.controllers
                    .iter_mut()
                    .map(|(custody_key, group)| {
                        controller_action(
                            custody_key.clone(),
                            group.update(ControllerMessage::State(shared.clone())),
                        )
                    })
                    .chain([discovery])
                    .collect()
            }
        }
    }

    pub fn subscription(&self) -> Subscription<GamepadMessage> {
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
