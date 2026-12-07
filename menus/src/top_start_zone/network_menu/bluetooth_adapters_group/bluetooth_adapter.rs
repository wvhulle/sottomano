use std::{collections::BTreeMap, mem::take};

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
use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::BluetoothAdapter,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::Config;

use super::{
    adapter_power::{AdapterPowerControl, AdapterPowerMessage, BLUETOOTH_POWER_NAME},
    adapter_radio::{AdapterNaming, AdapterRadio, BLUETOOTH_ADAPTER_NAME},
    connected_device::{ConnectedPeripheral, ConnectedPeripheralMessage, PeripheralRowInput},
    reconnect_churn_counting::ReconnectHistory,
};
use crate::{
    group_indicators::node_tree::{
        GroupState, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PinState, RestoredStates,
    },
    top_end_zone::gaming_menu::gamepad_group::GamepadGroup,
    top_start_zone::network_menu::discovery_freshness::DiscoveryFreshness,
};

pub struct BluetoothAdapterReadings {
    pub adapter: BluetoothAdapter,
    pub naming: AdapterNaming,
    pub kernel_errors: Vec<DeviceKernelError>,
    pub freshness: DiscoveryFreshness,
}

#[derive(Clone, Copy)]
pub struct BluetoothRowInput<'input> {
    pub readings: &'input BluetoothAdapterReadings,
    pub place: NodePlace,
}

#[derive(Clone, Copy)]
pub struct BluetoothAdapterInput<'input> {
    pub gamepad: &'input GamepadGroup,
    pub reconnects: &'input ReconnectHistory,
    pub place: NodePlace,
}

pub struct BluetoothAdapterGroup {
    pub name: NodeName,
    pub readings: BluetoothAdapterReadings,
    pub radio: AdapterRadio,
    pub power: AdapterPowerControl,
    pub peripherals: BTreeMap<String, ConnectedPeripheral>,
    pub restored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum BluetoothAdapterMessage {
    Radio(NodeStateMessage),
    Power(AdapterPowerMessage),
    Peripheral(String, ConnectedPeripheralMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for BluetoothAdapterMessage {
    fn from(message: NodeStateMessage) -> Self {
        BluetoothAdapterMessage::State(message)
    }
}

fn adapter_group_title(naming: &AdapterNaming) -> NodeName {
    match naming {
        AdapterNaming::SoleAdapter => {
            NodeName::fixed(IndicatorGroupFamily::BluetoothAdapters.title())
        }
        AdapterNaming::OneOfSeveral { label } => NodeName::Named(
            format!(
                "{} {label}",
                IndicatorGroupFamily::BluetoothAdapters.title()
            )
            .into(),
        ),
    }
}

fn peripheral_action(
    address: &str,
    action: NodeAction<ConnectedPeripheralMessage>,
) -> NodeAction<BluetoothAdapterMessage> {
    let address = address.to_owned();
    action.map(move |message| BluetoothAdapterMessage::Peripheral(address.clone(), message))
}

impl BluetoothAdapterGroup {
    #[must_use]
    pub fn new(readings: BluetoothAdapterReadings) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::BluetoothAdapters,
            readings.adapter.controller_name.clone(),
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            name: adapter_group_title(&readings.naming),
            readings,
            radio: AdapterRadio {
                state: row_state(BLUETOOTH_ADAPTER_NAME),
            },
            power: AdapterPowerControl {
                state: row_state(BLUETOOTH_POWER_NAME),
            },
            peripherals: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
            state,
        }
    }

    pub fn renew(&mut self, readings: BluetoothAdapterReadings) {
        self.name = adapter_group_title(&readings.naming);
        self.readings = readings;
        let mut previous = take(&mut self.peripherals);
        let connected = self.readings.adapter.power.connected_devices();
        self.peripherals = connected
            .iter()
            .map(|device| {
                let peripheral = match previous.remove(&device.address) {
                    Some(mut kept) => {
                        kept.device = device.clone();
                        kept
                    }
                    None => {
                        let mut state = IndicatorState::from(
                            self.state.row_key(ConnectedPeripheral::row_name(device)),
                        );
                        self.restored.prepare(&mut state, &self.state.setting());
                        ConnectedPeripheral {
                            state,
                            device: device.clone(),
                        }
                    }
                };
                (device.address.clone(), peripheral)
            })
            .collect();
    }

    fn row_input(&self, place: NodePlace) -> BluetoothRowInput<'_> {
        BluetoothRowInput {
            readings: &self.readings,
            place,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, BluetoothAdapterMessage> {
        IconGlyph::from(Phosphor::BluetoothConnected(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, BluetoothAdapterMessage> {
        self.radio
            .view(config, clock, self.row_input(place))
            .map(BluetoothAdapterMessage::Radio)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: BluetoothAdapterInput<'node>,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, BluetoothAdapterMessage>) -> Placed,
    ) -> Vec<Placed> {
        let row_input = self.row_input(input.place);
        let peripheral_input = PeripheralRowInput {
            readings: &self.readings,
            gamepad: input.gamepad,
            reconnects: input.reconnects,
            place: input.place,
        };
        let radio_row = shown(&self.radio.state).then(|| {
            placed(
                &self.radio.state,
                self.radio
                    .view(config, clock, row_input)
                    .map(BluetoothAdapterMessage::Radio),
            )
        });
        let power_row = shown(&self.power.state).then(|| {
            placed(
                &self.power.state,
                self.power
                    .view(config, clock, row_input)
                    .map(BluetoothAdapterMessage::Power),
            )
        });
        radio_row
            .into_iter()
            .chain(power_row)
            .chain(
                self.peripherals
                    .iter()
                    .filter(|(_, peripheral)| shown(&peripheral.state))
                    .map(|(address, peripheral)| {
                        placed(
                            &peripheral.state,
                            peripheral
                                .view(config, clock, peripheral_input)
                                .map(move |message| {
                                    BluetoothAdapterMessage::Peripheral(address.clone(), message)
                                }),
                        )
                    }),
            )
            .collect()
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        gamepad: &'node GamepadGroup,
        reconnects: &'node ReconnectHistory,
    ) -> Vec<MenuItem<'node, BluetoothAdapterMessage>> {
        self.placed_rows(
            config,
            clock,
            BluetoothAdapterInput {
                gamepad,
                reconnects,
                place: NodePlace::MenuRow(layout),
            },
            |_| true,
            IndicatorState::menu_item,
        )
    }

    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        row: &NodeName,
        gamepad: &GamepadGroup,
        reconnects: &ReconnectHistory,
    ) -> NodeCard {
        let headline_name = self.radio.name();
        let row = self.state.headline_row(row, &headline_name);
        let readings = &self.readings;
        let input = self.row_input(NodePlace::PanelItem);
        match row {
            name if *name == self.radio.name() => NodeCard::described(
                self.radio.sections(readings, clock),
                &self.radio.gestures(config, input),
            ),
            name if *name == self.power.name() => NodeCard::described(
                self.power.sections(readings),
                &self.power.gestures(config, input),
            ),
            name => self
                .peripherals
                .values()
                .find(|peripheral| peripheral.name() == *name)
                .map(|peripheral| {
                    let peripheral_input = PeripheralRowInput {
                        readings,
                        gamepad,
                        reconnects,
                        place: NodePlace::PanelItem,
                    };
                    NodeCard::described(
                        peripheral.sections(peripheral_input, clock),
                        &peripheral.gestures(config, peripheral_input),
                    )
                })
                .unwrap_or_else(|| NodeCard {
                    sections: Vec::new(),
                    press_actions: Vec::new(),
                }),
        }
    }

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BluetoothAdapterMessage> {
        NodeAction::Batch(
            [
                self.radio
                    .update(message.clone(), config, clock)
                    .map(BluetoothAdapterMessage::Radio),
                self.power
                    .update(AdapterPowerMessage::State(message.clone()), config, clock)
                    .map(BluetoothAdapterMessage::Power),
            ]
            .into_iter()
            .chain(self.peripherals.iter_mut().map(|(address, peripheral)| {
                peripheral_action(
                    address,
                    peripheral.update(
                        ConnectedPeripheralMessage::State(message.clone()),
                        config,
                        clock,
                    ),
                )
            }))
            .collect(),
        )
    }
}

impl PanelNode for BluetoothAdapterGroup {
    type Message = BluetoothAdapterMessage;
    type Input<'input> = BluetoothAdapterInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: BluetoothAdapterInput<'node>,
    ) -> Element<'node, BluetoothAdapterMessage> {
        match input.place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.headline_view(config, clock, NodePlace::Handle(Default::default())))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            self.radio
                                .icon_view(config, &self.readings, clock)
                                .map(BluetoothAdapterMessage::Radio),
                        )
                        .value(
                            self.radio
                                .value_view(config, &self.readings, clock)
                                .map(BluetoothAdapterMessage::Radio),
                        )
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        input,
                        |state| state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![
                self.icon_view(config),
                self.headline_view(config, clock, input.place)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: BluetoothAdapterMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BluetoothAdapterMessage> {
        match message {
            BluetoothAdapterMessage::Radio(message) => self
                .radio
                .update(message, config, clock)
                .map(BluetoothAdapterMessage::Radio),
            BluetoothAdapterMessage::Power(message) => self
                .power
                .update(message, config, clock)
                .map(BluetoothAdapterMessage::Power),
            BluetoothAdapterMessage::Peripheral(address, message) => {
                let Some(peripheral) = self.peripherals.get_mut(&address) else {
                    return NodeAction::None;
                };
                peripheral_action(&address, peripheral.update(message, config, clock))
            }
            BluetoothAdapterMessage::State(NodeStateMessage::Restore(stored)) => {
                self.restored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored.into(), self.to_rows(&message, config, clock)])
            }
            BluetoothAdapterMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed.into(), self.to_rows(&inherit, config, clock)])
            }
        }
    }
}
