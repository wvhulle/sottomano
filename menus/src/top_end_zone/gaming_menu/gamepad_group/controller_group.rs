use corredo::{
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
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
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    GamepadTransport, InputRoute,
};
use sottomano_toml_config::Config;

use super::{
    ControllerRowInput,
    compositor_driving::{COMPOSITOR_DRIVING_NAME, CompositorDrivingMessage, CompositorDrivingRow},
    connected_controller::{CONNECTED_CONTROLLER_NAME, ConnectedControllerRow},
    controller_battery::{CONTROLLER_BATTERY_NAME, ControllerBattery, ControllerBatteryRow},
    controller_link::{CONTROLLER_LINK_NAME, ControllerLinkRow},
    steam_firmware::{STEAM_FIRMWARE_NAME, SteamFirmware, SteamFirmwareRow},
    steam_radio::{STEAM_RADIO_NAME, SteamRadio, SteamRadioRow},
    usb_cable::{USB_CABLE_NAME, UsbCableMessage, UsbCableRow, usb_cable_role},
};
use crate::{
    bottom_end_zone::session_menu::RowSelection,
    group_indicators::node_tree::{
        AlertDeclaration, GroupState, IndicatorState, NodeAction, NodeCard, NodePlace,
        NodeStateMessage, PanelItem, PanelNode, PinState,
    },
};

pub struct ControllerGroup {
    pub name: NodeName,
    pub connected: ConnectedControllerRow,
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

fn kernel_link_shown(input: ControllerRowInput<'_>) -> bool {
    !matches!(input.link.transport, GamepadTransport::Bluetooth { .. })
        && input.link.input_route == InputRoute::Kernel
}

impl ControllerGroup {
    #[must_use]
    pub fn new(custody_key: String, name: NodeName) -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::durable(
                IndicatorGroupFamily::Gamepad,
                custody_key,
            ))
        };
        let row_state = |row_name| IndicatorState::from(state.row_key(NodeName::fixed(row_name)));
        Self {
            name,
            connected: ConnectedControllerRow {
                state: row_state(CONNECTED_CONTROLLER_NAME),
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

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, ControllerMessage> {
        IconGlyph::from(Phosphor::Joystick(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: ControllerRowInput<'node>,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ControllerMessage>> {
        self.placed_rows(
            config,
            clock,
            ControllerRowInput {
                place: NodePlace::MenuRow(layout),
                ..input
            },
            RowSelection::Listed,
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        row_input: ControllerRowInput<'node>,
        selection: RowSelection,
        placed: impl Fn(&IndicatorState, Element<'node, ControllerMessage>) -> Placed,
    ) -> Vec<Placed> {
        let connected = selection
            .admits(self.connected.state.effective_pin())
            .then(|| {
                placed(
                    &self.connected.state,
                    self.connected
                        .view(config, clock, row_input)
                        .map(ControllerMessage::Connected),
                )
            });
        let compositor_driving = selection
            .admits(self.compositor_driving.state.effective_pin())
            .then(|| {
                placed(
                    &self.compositor_driving.state,
                    self.compositor_driving
                        .view(config, clock, row_input)
                        .map(ControllerMessage::CompositorDriving),
                )
            });
        let kernel_link = (kernel_link_shown(row_input)
            && selection.admits(self.link.state.effective_pin()))
        .then(|| {
            placed(
                &self.link.state,
                self.link
                    .view(config, clock, row_input)
                    .map(ControllerMessage::Link),
            )
        });
        let radio = SteamRadio::measured(row_input.link)
            .filter(|_| selection.admits(self.radio.state.effective_pin()))
            .map(|_| {
                placed(
                    &self.radio.state,
                    self.radio
                        .view(config, clock, row_input)
                        .map(ControllerMessage::Radio),
                )
            });
        let battery = ControllerBattery::shown_battery(row_input.gamepad, row_input.link)
            .filter(|_| selection.admits(self.battery.state.effective_pin()))
            .map(|_| {
                placed(
                    &self.battery.state,
                    self.battery
                        .view(config, clock, row_input)
                        .map(ControllerMessage::Battery),
                )
            });
        let firmware = SteamFirmware::pending(row_input.link)
            .filter(|_| selection.admits(self.firmware.state.effective_pin()))
            .map(|_| {
                placed(
                    &self.firmware.state,
                    self.firmware
                        .view(config, clock, row_input)
                        .map(ControllerMessage::Firmware),
                )
            });
        let usb_cable = usb_cable_role(row_input.link.transport)
            .filter(|_| selection.admits(self.usb_cable.state.effective_pin()))
            .map(|_| {
                placed(
                    &self.usb_cable.state,
                    self.usb_cable
                        .view(config, clock, row_input)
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

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        input: ControllerRowInput<'_>,
        row: &NodeName,
    ) -> NodeCard {
        let headline_name = self.connected.name();
        let row = self.state.headline_row(row, &headline_name);
        let row_input = ControllerRowInput {
            place: NodePlace::PanelItem,
            ..input
        };
        match row {
            name if *name == self.connected.name() => NodeCard::described(
                self.connected.sections(&input.connected_controller(config)),
                &self.connected.gestures(config, row_input),
            ),
            name if *name == self.compositor_driving.name() => NodeCard::described(
                self.compositor_driving.sections(input),
                &self.compositor_driving.gestures(config, row_input),
            ),
            name if *name == self.link.name() => NodeCard::described(
                self.link.sections(input, clock),
                &self.link.gestures(config, row_input),
            ),
            name if *name == self.radio.name() => NodeCard::described(
                self.radio.sections(input),
                &self.radio.gestures(config, row_input),
            ),
            name if *name == self.battery.name() => NodeCard::described(
                self.battery.sections(input),
                &self.battery.gestures(config, row_input),
            ),
            name if *name == self.firmware.name() => NodeCard::described(
                self.firmware.sections(input),
                &self.firmware.gestures(config, row_input),
            ),
            name if *name == self.usb_cable.name() => NodeCard::described(
                self.usb_cable.sections(input),
                &self.usb_cable.gestures(config, row_input),
            ),
            _ => NodeCard::default(),
        }
    }

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ControllerMessage> {
        NodeAction::Batch(vec![
            self.connected
                .update(message.clone(), config, clock)
                .map(ControllerMessage::Connected),
            self.compositor_driving
                .update(
                    CompositorDrivingMessage::State(message.clone()),
                    config,
                    clock,
                )
                .map(ControllerMessage::CompositorDriving),
            self.link
                .update(message.clone(), config, clock)
                .map(ControllerMessage::Link),
            self.radio
                .update(message.clone(), config, clock)
                .map(ControllerMessage::Radio),
            self.battery
                .update(message.clone(), config, clock)
                .map(ControllerMessage::Battery),
            self.firmware
                .update(message.clone(), config, clock)
                .map(ControllerMessage::Firmware),
            self.usb_cable
                .update(UsbCableMessage::State(message.clone()), config, clock)
                .map(ControllerMessage::UsbCable),
        ])
    }
}

impl PanelNode for ControllerGroup {
    type Message = ControllerMessage;
    type Input<'input> = ControllerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: ControllerRowInput<'node>,
    ) -> Element<'node, ControllerMessage> {
        let connected = input.connected_controller(config);
        let headline: Element<'node, ControllerMessage> = row![
            self.connected
                .icon_view(config, &connected, connected.status_look())
                .map(ControllerMessage::Connected),
            self.connected
                .value_view(config, &connected)
                .map(ControllerMessage::Connected),
        ]
        .spacing(config.theme.spacing.item_gap)
        .align_y(Alignment::Center)
        .into();
        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(headline)
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => {
                let pinned_headline = (self.state.pin == PinState::Pinned)
                    .then(|| PanelItem::new(headline).group_view(&self.state, config));
                Row::with_children(pinned_headline.into_iter().chain(self.placed_rows(
                    config,
                    clock,
                    input,
                    RowSelection::Pinned,
                    |_row_state, element| element,
                )))
                .align_y(Alignment::Center)
                .into()
            }
            NodePlace::Handle(_) => row![self.icon_view(config), headline]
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
    ) -> NodeAction<ControllerMessage> {
        match message {
            ControllerMessage::Connected(message) => self
                .connected
                .update(message, config, clock)
                .map(ControllerMessage::Connected),
            ControllerMessage::CompositorDriving(message) => self
                .compositor_driving
                .update(message, config, clock)
                .map(ControllerMessage::CompositorDriving),
            ControllerMessage::Link(message) => self
                .link
                .update(message, config, clock)
                .map(ControllerMessage::Link),
            ControllerMessage::Radio(message) => self
                .radio
                .update(message, config, clock)
                .map(ControllerMessage::Radio),
            ControllerMessage::Battery(message) => self
                .battery
                .update(message, config, clock)
                .map(ControllerMessage::Battery),
            ControllerMessage::Firmware(message) => self
                .firmware
                .update(message, config, clock)
                .map(ControllerMessage::Firmware),
            ControllerMessage::UsbCable(message) => self
                .usb_cable
                .update(message, config, clock)
                .map(ControllerMessage::UsbCable),
            ControllerMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            ControllerMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }
}
