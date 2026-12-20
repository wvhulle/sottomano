use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use gamepad_steer_proxy::{
    connected_gamepads::{GamepadTransport, InputRoute},
    controller_family::ControllerFamily,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use iced_controller_diagram::ControllerArtwork;
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        AlertDeclaration, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState,
    },
    row_selection::RowSelection,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_toml_config::Config;

use super::{
    ControllerRowFromParent,
    compositor_driving::{COMPOSITOR_DRIVING_NAME, CompositorDrivingMessage, CompositorDrivingRow},
    connected_controller::{CONNECTED_CONTROLLER_NAME, ConnectedControllerRow},
    controller_battery::{CONTROLLER_BATTERY_NAME, ControllerBattery, ControllerBatteryRow},
    controller_link::{CONTROLLER_LINK_NAME, ControllerLinkRow},
    steam_firmware::{STEAM_FIRMWARE_NAME, SteamFirmware, SteamFirmwareRow},
    steam_radio::{STEAM_RADIO_NAME, SteamRadio, SteamRadioRow},
    usb_cable::{USB_CABLE_NAME, UsbCableMessage, UsbCableRow},
};

pub struct ControllerGroup<Family> {
    pub name: NodeName,
    pub connected: ConnectedControllerRow<Family>,
    pub compositor_driving: CompositorDrivingRow,
    pub link: ControllerLinkRow,
    pub radio: SteamRadioRow,
    pub battery: ControllerBatteryRow,
    pub firmware: SteamFirmwareRow,
    pub usb_cable: UsbCableRow,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum ControllerMessage {
    Connected(NodeStateMessage),
    CompositorDriving(CompositorDrivingMessage),
    Link(NodeStateMessage),
    Radio(NodeStateMessage),
    Battery(NodeStateMessage),
    Firmware(NodeStateMessage),
    UsbCable(UsbCableMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ControllerMessage {
    fn from(message: NodeStateMessage) -> Self {
        ControllerMessage::State(message)
    }
}

fn kernel_link_shown(input: ControllerRowFromParent<'_>) -> bool {
    !matches!(input.link.transport, GamepadTransport::Bluetooth { .. })
        && input.link.input_route == InputRoute::Kernel
}

impl<Family: ControllerFamily> ControllerGroup<Family> {
    #[must_use]
    pub fn new(custody_key: String, name: NodeName, family: Family) -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::durable(
                IndicatorGroupFamily::Gamepad,
                custody_key,
            ))
        };
        let row_state = |row_name| IndicatorState::from(state.row_key(&NodeName::fixed(row_name)));
        Self {
            name,
            connected: ConnectedControllerRow {
                state: row_state(CONNECTED_CONTROLLER_NAME),
                artwork: ControllerArtwork::loaded(family.front_artwork_path()),
                family,
            },
            compositor_driving: CompositorDrivingRow {
                state: row_state(COMPOSITOR_DRIVING_NAME),
            },
            link: ControllerLinkRow {
                state: row_state(CONTROLLER_LINK_NAME),
            },
            radio: SteamRadioRow {
                state: row_state(STEAM_RADIO_NAME),
            },
            battery: ControllerBatteryRow {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    ..row_state(CONTROLLER_BATTERY_NAME)
                },
            },
            firmware: SteamFirmwareRow {
                state: row_state(STEAM_FIRMWARE_NAME),
            },
            usb_cable: UsbCableRow {
                state: row_state(USB_CABLE_NAME),
            },
            state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: ControllerRowFromParent<'node>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ControllerMessage>> {
        self.placed_rows(
            config,
            clock,
            input,
            DrawPlacement::MenuRow(layout),
            RowSelection::Listed,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        row_input: ControllerRowFromParent<'node>,
        placement: DrawPlacement,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, ControllerMessage>) -> Placed,
    ) -> Vec<Placed> {
        let connected = selection
            .admits(self.connected.state.effective_pin(&self.state))
            .then(|| {
                placed(
                    &self.connected.state,
                    self.connected
                        .view(config, clock, placement, row_input, &self.state)
                        .map(ControllerMessage::Connected),
                )
            });
        let compositor_driving = selection
            .admits(self.compositor_driving.state.effective_pin(&self.state))
            .then(|| {
                placed(
                    &self.compositor_driving.state,
                    self.compositor_driving
                        .view(config, clock, placement, row_input, &self.state)
                        .map(ControllerMessage::CompositorDriving),
                )
            });
        let kernel_link = (kernel_link_shown(row_input)
            && selection.admits(self.link.state.effective_pin(&self.state)))
        .then(|| {
            placed(
                &self.link.state,
                self.link
                    .view(config, clock, placement, row_input, &self.state)
                    .map(ControllerMessage::Link),
            )
        });
        let radio = SteamRadio::measured(row_input.link)
            .filter(|_| selection.admits(self.radio.state.effective_pin(&self.state)))
            .map(|_| {
                placed(
                    &self.radio.state,
                    self.radio
                        .view(config, clock, placement, row_input, &self.state)
                        .map(ControllerMessage::Radio),
                )
            });
        let battery = ControllerBattery::shown_battery(row_input.gamepad, row_input.link)
            .filter(|_| selection.admits(self.battery.state.effective_pin(&self.state)))
            .map(|_| {
                placed(
                    &self.battery.state,
                    self.battery
                        .view(config, clock, placement, row_input, &self.state)
                        .map(ControllerMessage::Battery),
                )
            });
        let firmware = SteamFirmware::pending(row_input.link)
            .filter(|_| selection.admits(self.firmware.state.effective_pin(&self.state)))
            .map(|_| {
                placed(
                    &self.firmware.state,
                    self.firmware
                        .view(config, clock, placement, row_input, &self.state)
                        .map(ControllerMessage::Firmware),
                )
            });
        let usb_cable = row_input
            .link
            .transport
            .usb_cable_role()
            .filter(|_| selection.admits(self.usb_cable.state.effective_pin(&self.state)))
            .map(|_| {
                placed(
                    &self.usb_cable.state,
                    self.usb_cable
                        .view(config, clock, placement, row_input, &self.state)
                        .map(ControllerMessage::UsbCable),
                )
            });
        connected
            .into_iter()
            .chain(compositor_driving)
            .chain(kernel_link)
            .chain(radio)
            .chain(battery)
            .chain(firmware)
            .chain(usb_cable)
            .collect()
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ControllerMessage> {
        NodeAction::Batch(vec![
            self.connected
                .update(message.clone(), config, clock, &self.state)
                .map(ControllerMessage::Connected),
            self.compositor_driving
                .update(
                    CompositorDrivingMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ControllerMessage::CompositorDriving),
            self.link
                .update(message.clone(), config, clock, &self.state)
                .map(ControllerMessage::Link),
            self.radio
                .update(message.clone(), config, clock, &self.state)
                .map(ControllerMessage::Radio),
            self.battery
                .update(message.clone(), config, clock, &self.state)
                .map(ControllerMessage::Battery),
            self.firmware
                .update(message.clone(), config, clock, &self.state)
                .map(ControllerMessage::Firmware),
            self.usb_cable
                .update(
                    UsbCableMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(ControllerMessage::UsbCable),
        ])
    }
}

impl<Family: ControllerFamily> PanelNode for ControllerGroup<Family> {
    type Message = ControllerMessage;
    type FromParent<'parent> = ControllerRowFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ControllerMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, ControllerMessage> {
            IconGlyph::from(Phosphor::Joystick(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        let connected = self.connected.connected_controller(from_parent);
        let headline: Element<'node, ControllerMessage> = row![
            ConnectedControllerRow::<Family>::icon_view(
                config,
                &connected,
                connected.status_look()
            )
            .map(ControllerMessage::Connected),
            ConnectedControllerRow::<Family>::value_view(config, &connected)
                .map(ControllerMessage::Connected),
        ]
        .spacing(config.theme.spacing.item_gap)
        .align_y(Alignment::Center)
        .into();
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(headline)
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => {
                let pinned_headline = (self.state.pin == PinState::Pinned)
                    .then(|| PanelItem::new(headline).group_view(&self.state, config));
                Row::with_children(pinned_headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    from_parent,
                    DrawPlacement::PanelItem,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            DrawPlacement::Handle(_) => row![icon_view(config), headline]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn update(
        &mut self,
        message: ControllerMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ControllerMessage> {
        match message {
            ControllerMessage::Connected(message) => self
                .connected
                .update(message, config, clock, &self.state)
                .map(ControllerMessage::Connected),
            ControllerMessage::CompositorDriving(message) => self
                .compositor_driving
                .update(message, config, clock, &self.state)
                .map(ControllerMessage::CompositorDriving),
            ControllerMessage::Link(message) => self
                .link
                .update(message, config, clock, &self.state)
                .map(ControllerMessage::Link),
            ControllerMessage::Radio(message) => self
                .radio
                .update(message, config, clock, &self.state)
                .map(ControllerMessage::Radio),
            ControllerMessage::Battery(message) => self
                .battery
                .update(message, config, clock, &self.state)
                .map(ControllerMessage::Battery),
            ControllerMessage::Firmware(message) => self
                .firmware
                .update(message, config, clock, &self.state)
                .map(ControllerMessage::Firmware),
            ControllerMessage::UsbCable(message) => self
                .usb_cable
                .update(message, config, clock, &self.state)
                .map(ControllerMessage::UsbCable),
            ControllerMessage::State(
                message
                @ (NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            ControllerMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
