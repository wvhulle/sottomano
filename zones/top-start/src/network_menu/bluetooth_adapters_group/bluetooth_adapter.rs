use std::{collections::BTreeMap, mem::take};

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
    PanelItem, PanelNode, PinState, RestoredStates,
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
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::{BluetoothAdapter, BluetoothSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrorsSource,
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
    pub kernel_errors: &'parent LatestSourceValue<DeviceKernelErrorsSource>,
    pub discovery: &'parent LatestSourceValue<BluetoothSource>,
}

#[derive(Clone, Copy)]
pub struct BluetoothAdapterFromParent<'parent> {
    pub connected_controllers: &'parent LatestSourceValue<ConnectedControllersSource>,
    pub reconnects: &'parent ReconnectHistory,
    pub kernel_errors: &'parent LatestSourceValue<DeviceKernelErrorsSource>,
    pub discovery: &'parent LatestSourceValue<BluetoothSource>,
}

pub struct BluetoothAdapterGroup {
    pub name: NodeName,
    pub adapter: BluetoothAdapter,
    pub naming: AdapterNaming,
    pub radio: AdapterRadio,
    pub power: AdapterPowerControl,
    pub peripherals: BTreeMap<String, ConnectedPeripheral>,
    pub restored: RestoredStates,
    pub system_bus: BusLink<SystemBus>,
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
    pub(super) fn row_input<'node>(
        &'node self,
        from_parent: BluetoothAdapterFromParent<'node>,
    ) -> BluetoothAdapterRowFromParent<'node> {
        BluetoothAdapterRowFromParent {
            adapter: &self.adapter,
            naming: &self.naming,
            kernel_errors: from_parent.kernel_errors,
            discovery: from_parent.discovery,
        }
    }

    #[must_use]
    pub fn new(
        adapter: BluetoothAdapter,
        naming: AdapterNaming,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::BluetoothAdapters,
            adapter.controller_name.clone(),
        ));
        let row_state = |name| IndicatorState::from(state.row_key(&NodeName::fixed(name)));
        Self {
            name: adapter_group_title(&naming),
            adapter,
            naming,
            radio: AdapterRadio {
                state: row_state(BLUETOOTH_ADAPTER_NAME),
            },
            power: AdapterPowerControl {
                system_bus: system_bus.clone(),
                state: row_state(BLUETOOTH_POWER_NAME),
            },
            peripherals: BTreeMap::new(),
            restored: RestoredStates::Unrestored,
            system_bus: system_bus.clone(),
            state,
        }
    }

    pub fn renew(&mut self, adapter: BluetoothAdapter, naming: AdapterNaming) {
        self.name = adapter_group_title(&naming);
        self.adapter = adapter;
        self.naming = naming;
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
                        self.state.row_key(&ConnectedPeripheral::row_name(device)),
                    );
                    self.restored.prepare(&mut state);
                    ConnectedPeripheral {
                        system_bus: self.system_bus.clone(),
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
        from_parent: BluetoothAdapterFromParent<'node>,
    ) -> Element<'node, BluetoothAdapterMessage> {
        self.radio
            .view(
                config,
                clock,
                place,
                self.row_input(from_parent),
                &self.state,
            )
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
        let row_input = self.row_input(input);
        let peripheral_input = PeripheralRowFromParent {
            row_input,
            connected_controllers: input.connected_controllers,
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
        from_parent: BluetoothAdapterFromParent<'node>,
    ) -> Vec<MenuItem<'node, BluetoothAdapterMessage>> {
        self.placed_rows(
            config,
            clock,
            from_parent,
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
        from_parent: BluetoothAdapterFromParent<'_>,
    ) -> Option<HoverCard> {
        let headline_name = self.radio.name();
        let row = self.state.headline_row(row, &headline_name);
        let input = self.row_input(from_parent);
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
                        row_input: input,
                        connected_controllers: from_parent.connected_controllers,
                        reconnects: from_parent.reconnects,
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
                        from_parent,
                    ))
                    .toggles(self.state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(
                            AdapterRadio::icon_view(config, self.row_input(from_parent), clock)
                                .map(BluetoothAdapterMessage::Radio),
                        )
                        .value(
                            AdapterRadio::value_view(config, self.row_input(from_parent), clock)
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
                self.headline_view(config, clock, placement, from_parent)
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
            BluetoothAdapterMessage::State(message @ NodeStateMessage::BusConnectionChanged(_)) => {
                self.system_bus.adopt(&message);
                self.forward_to_rows(&message, config, clock)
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
