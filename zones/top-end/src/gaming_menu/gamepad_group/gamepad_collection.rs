use corredo::popovers::MenuRowLayout;
use gamepad_steer_nintendo::NINTENDO_USB_VENDOR;
use gamepad_steer_playstation::SONY_USB_VENDOR;
use gamepad_steer_proxy::{
    gamepad_roster::{ControllerCustody, DeviceDiscovery},
    steer_bus::hand_over_controller,
};
use gamepad_steer_steam::STEAM_USB_VENDOR;
use iced::{
    Alignment, Element, Subscription,
    widget::{Column, Row},
};
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::node_tree::{
        BusLink, CardedNode, CascadeGroup, DrawPlacement, NodeAction, PanelNode,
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
    ControllerMessage, ControllerRowFromParent, DiscoveryMessage, GamepadGroup, GamepadMessage,
    NetworkLinkReadings, RosterController, compositor_driving::CompositorDrivingMessage,
    usb_cable::UsbCableMessage,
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
                let input = self.controller_input(network_links, controller);
                self.playstation_controllers
                    .cascade_group(input, config, clock, layout)
                    .or_else(|| {
                        self.nintendo_controllers
                            .cascade_group(input, config, clock, layout)
                    })
                    .or_else(|| {
                        self.steam_controllers
                            .cascade_group(input, config, clock, layout)
                    })
                    .or_else(|| {
                        self.xbox_layout_controllers
                            .cascade_group(input, config, clock, layout)
                    })
            })
            .chain(discovery)
            .collect()
    }

    fn controller_input<'node>(
        &'node self,
        network_links: NetworkLinkReadings<'node>,
        controller: RosterController<'node>,
    ) -> ControllerRowFromParent<'node> {
        ControllerRowFromParent::controller_row_input(
            network_links,
            &self.gamepad_state,
            controller,
        )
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
    pub fn card(
        &self,
        network_links: NetworkLinkReadings<'_>,
        key: &IndicatorKey,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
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
                let input = self.controller_input(network_links, controller);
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
                let input = self.controller_input(network_links, controller);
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
                            .find(|physical| physical.link.custody_key() == custody_key)
                            .and_then(|physical| roster.bluetooth_address(physical.gamepad.slot))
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
        self.session_bus
            .subscription(pushed_subscription::<GamepadRoster>)
            .map(|outcome| GamepadMessage::Roster(Box::new(outcome)))
    }
}
