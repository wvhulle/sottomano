use std::{collections::BTreeMap, mem::take};

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::{
    gamepad_roster::GamepadRoster,
    group_indicators::node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState, RestoredStates,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::{Bluetooth, BluetoothAdapter},
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrors,
};
use sottomano_toml_config::Config;

use super::{
    adapter_power::{AdapterPowerControl, AdapterPowerMessage, BLUETOOTH_POWER_NAME},
    adapter_radio::{AdapterNaming, AdapterRadio, BLUETOOTH_ADAPTER_NAME},
    connected_device::{ConnectedPeripheral, ConnectedPeripheralMessage, PeripheralRowFromParent},
    reconnect_churn_counting::ReconnectHistory,
};

#[derive(Clone, Copy)]
pub struct BluetoothAdapterRowFromParent<'parent> {
    pub adapter: &'parent BluetoothAdapter,
    pub naming: &'parent AdapterNaming,
    pub kernel_errors: &'parent LatestSourceValue<DeviceKernelErrors>,
    pub discovery: &'parent LatestSourceValue<Bluetooth>,
}

#[derive(Clone, Copy)]
pub struct BluetoothAdapterFromParent<'parent> {
    pub gamepad_roster: &'parent LatestSourceValue<GamepadRoster>,
    pub reconnects: &'parent ReconnectHistory,
}

pub struct BluetoothAdapterGroup {
    pub name: NodeName,
    pub adapter: BluetoothAdapter,
    pub naming: AdapterNaming,
    pub kernel_errors: LatestSourceValue<DeviceKernelErrors>,
    pub discovery: LatestSourceValue<Bluetooth>,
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
    pub(super) fn row_input(&self) -> BluetoothAdapterRowFromParent<'_> {
        BluetoothAdapterRowFromParent {
            adapter: &self.adapter,
            naming: &self.naming,
            kernel_errors: &self.kernel_errors,
            discovery: &self.discovery,
        }
    }

    #[must_use]
    pub fn new(adapter: BluetoothAdapter, naming: AdapterNaming) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::BluetoothAdapters,
            adapter.controller_name.clone(),
        ));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            name: adapter_group_title(&naming),
            adapter,
            naming,
            kernel_errors: LatestSourceValue::default(),
            discovery: LatestSourceValue::default(),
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

    pub fn renew(
        &mut self,
        adapter: BluetoothAdapter,
        naming: AdapterNaming,
        kernel_errors: &LatestSourceValue<DeviceKernelErrors>,
        discovery: &LatestSourceValue<Bluetooth>,
    ) {
        self.name = adapter_group_title(&naming);
        self.adapter = adapter;
        self.naming = naming;
        self.kernel_errors = kernel_errors.clone();
        self.discovery = discovery.clone();
        let mut previous = take(&mut self.peripherals);
        let connected = self.adapter.power.connected_devices();
        self.peripherals = connected
            .iter()
            .map(|device| {
                let peripheral = if let Some(mut kept) = previous.remove(&device.address) {
                    kept.device = device.clone();
                    kept
                } else {
                    let mut state = IndicatorState::from(
                        self.state.row_key(ConnectedPeripheral::row_name(device)),
                    );
                    self.restored.prepare(&mut state);
                    ConnectedPeripheral {
                        state,
                        device: device.clone(),
                    }
                };
                (device.address.clone(), peripheral)
            })
            .collect();
    }

    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, BluetoothAdapterMessage> {
        self.radio
            .view(config, clock, place, self.row_input(), &self.state)
            .map(BluetoothAdapterMessage::Radio)
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        input: BluetoothAdapterFromParent<'node>,
        placement: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, BluetoothAdapterMessage>) -> Placed,
    ) -> Vec<Placed> {
        let row_input = self.row_input();
        let peripheral_input = PeripheralRowFromParent {
            row_input: self.row_input(),
            gamepad_roster: input.gamepad_roster,
            reconnects: input.reconnects,
        };
        let radio_row = shown(&self.radio.state).then(|| {
            placed(
                &self.radio.state,
                self.radio
                    .view(config, clock, placement, row_input, &self.state)
                    .map(BluetoothAdapterMessage::Radio),
            )
        });
        let power_row = shown(&self.power.state).then(|| {
            placed(
                &self.power.state,
                self.power
                    .view(config, clock, placement, row_input, &self.state)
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
                                .view(config, clock, placement, peripheral_input, &self.state)
                                .map(move |message| {
                                    BluetoothAdapterMessage::Peripheral(address.clone(), message)
                                }),
                        )
                    }),
            )
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        gamepad_roster: &'node LatestSourceValue<GamepadRoster>,
        reconnects: &'node ReconnectHistory,
    ) -> Vec<MenuItem<'node, BluetoothAdapterMessage>> {
        self.placed_rows(
            config,
            clock,
            BluetoothAdapterFromParent {
                gamepad_roster,
                reconnects,
            },
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        row: &NodeName,
        gamepad_roster: &LatestSourceValue<GamepadRoster>,
        reconnects: &ReconnectHistory,
    ) -> Option<HoverCard> {
        let headline_name = self.radio.name();
        let row = self.state.headline_row(row, &headline_name);
        let row_input = self.row_input();
        let input = self.row_input();
        match row {
            name if *name == self.radio.name() => {
                Some(self.radio.hover_card(config, clock, input, &self.state))
            }
            name if *name == self.power.name() => {
                Some(self.power.hover_card(config, clock, input, &self.state))
            }
            name => self
                .peripherals
                .values()
                .find(|peripheral| peripheral.name() == *name)
                .map(|peripheral| {
                    let peripheral_input = PeripheralRowFromParent {
                        row_input,
                        gamepad_roster,
                        reconnects,
                    };
                    peripheral.hover_card(config, clock, peripheral_input, &self.state)
                }),
        }
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BluetoothAdapterMessage> {
        NodeAction::Batch(
            [
                self.radio
                    .update(message.clone(), config, clock, &self.state)
                    .map(BluetoothAdapterMessage::Radio),
                self.power
                    .update(
                        AdapterPowerMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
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
                        &self.state,
                    ),
                )
            }))
            .collect(),
        )
    }
}

impl PanelNode for BluetoothAdapterGroup {
    type Message = BluetoothAdapterMessage;
    type FromParent<'parent> = BluetoothAdapterFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BluetoothAdapterMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, BluetoothAdapterMessage> {
            IconGlyph::from(Phosphor::BluetoothConnected(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            AdapterRadio::icon_view(config, self.row_input(), clock)
                                .map(BluetoothAdapterMessage::Radio),
                        )
                        .value(
                            AdapterRadio::value_view(config, self.row_input(), clock)
                                .map(BluetoothAdapterMessage::Radio),
                        )
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        from_parent,
                        DrawPlacement::PanelItem,
                        |state| state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                icon_view(config),
                self.headline_view(config, clock, placement)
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
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BluetoothAdapterMessage> {
        match message {
            BluetoothAdapterMessage::Radio(message) => self
                .radio
                .update(message, config, clock, &self.state)
                .map(BluetoothAdapterMessage::Radio),
            BluetoothAdapterMessage::Power(message) => self
                .power
                .update(message, config, clock, &self.state)
                .map(BluetoothAdapterMessage::Power),
            BluetoothAdapterMessage::Peripheral(address, message) => {
                let Some(peripheral) = self.peripherals.get_mut(&address) else {
                    return NodeAction::None;
                };
                peripheral_action(
                    &address,
                    peripheral.update(message, config, clock, &self.state),
                )
            }
            BluetoothAdapterMessage::State(NodeStateMessage::Restore(stored)) => {
                self.restored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            BluetoothAdapterMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
