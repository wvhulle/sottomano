use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::bluetooth_adapter_indicators::BluetoothAdapterIndicatorKey,
};
use sottomano_system_readings::{
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::{BluetoothAdapter, BluetoothSource},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrorsSource,
};
use sottomano_toml_config::Config;

use super::{
    adapter_power::AdapterPowerControl,
    adapter_radio::{AdapterNaming, AdapterRadio},
    connected_device::ConnectedPeripheral,
    reconnect_churn_counting::ReconnectHistory,
};

#[derive(Clone, Copy)]
pub struct BluetoothReadings<'parent> {
    pub connected_controllers: &'parent LatestSourceValue<ConnectedControllersSource>,
    pub reconnects: &'parent ReconnectHistory,
    pub kernel_errors: &'parent LatestSourceValue<DeviceKernelErrorsSource>,
    pub discovery: &'parent LatestSourceValue<BluetoothSource>,
}

#[derive(Clone, Copy)]
pub struct BluetoothAdapterInput<'parent> {
    pub adapter: &'parent BluetoothAdapter,
    pub naming: &'parent AdapterNaming,
    pub connected_controllers: &'parent LatestSourceValue<ConnectedControllersSource>,
    pub reconnects: &'parent ReconnectHistory,
    pub kernel_errors: &'parent LatestSourceValue<DeviceKernelErrorsSource>,
    pub discovery: &'parent LatestSourceValue<BluetoothSource>,
    pub system_bus: &'parent BusLink<SystemBus>,
}

pub struct BluetoothAdapterGroup {
    pub adapter: BluetoothAdapter,
    pub naming: AdapterNaming,
    pub indicators: ChildNodes<BluetoothAdapterGroup>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone, Copy)]
pub enum BluetoothIndicatorMessage {
    PowerToggled,
    DisconnectPressed,
}

#[derive(Debug, Clone)]
pub enum BluetoothAdapterMessage {
    Indicator(KeyedChildEvent<BluetoothAdapterIndicatorKey, BluetoothIndicatorMessage>),
    State(NodeStateMessage),
}

fn adapter_group_title(naming: &AdapterNaming) -> String {
    match naming {
        AdapterNaming::SoleAdapter => IndicatorGroupFamily::BluetoothAdapters.title().to_owned(),
        AdapterNaming::OneOfSeveral { label } => format!(
            "{} {label}",
            IndicatorGroupFamily::BluetoothAdapters.title()
        ),
    }
}

impl From<KeyedChildEvent<BluetoothAdapterIndicatorKey, BluetoothIndicatorMessage>>
    for BluetoothAdapterMessage
{
    fn from(
        event: KeyedChildEvent<BluetoothAdapterIndicatorKey, BluetoothIndicatorMessage>,
    ) -> Self {
        BluetoothAdapterMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for BluetoothAdapterMessage {
    fn from(message: NodeStateMessage) -> Self {
        BluetoothAdapterMessage::State(message)
    }
}

impl Index<BluetoothAdapterIndicatorKey> for BluetoothAdapterGroup {
    type Output = dyn IndicatorNode<BluetoothAdapterGroup>;

    fn index(&self, key: BluetoothAdapterIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for BluetoothAdapterGroup {
    type ChildKey = BluetoothAdapterIndicatorKey;
    type Child = dyn IndicatorNode<BluetoothAdapterGroup>;
    type ChildMessage = BluetoothIndicatorMessage;
    type ChildInput<'parent> = BluetoothAdapterInput<'parent>;
    type Message = BluetoothAdapterMessage;

    fn child_keys(&self) -> impl Iterator<Item = BluetoothAdapterIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for BluetoothAdapterGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&adapter_group_title(&self.naming))
    }
}

impl BluetoothAdapterGroup {
    #[must_use]
    pub fn new(
        adapter: BluetoothAdapter,
        naming: AdapterNaming,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::BluetoothAdapters,
            adapter.controller_name.clone(),
        ));
        Self {
            adapter,
            naming,
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    BluetoothAdapterIndicatorKey::AdapterRadio,
                    AdapterRadio::default(),
                )
                .quiet(
                    &state,
                    BluetoothAdapterIndicatorKey::AdapterPower,
                    AdapterPowerControl::default(),
                ),
            state,
            system_bus: system_bus.clone(),
        }
    }

    pub fn renew(&mut self, adapter: BluetoothAdapter, naming: AdapterNaming) {
        self.adapter = adapter;
        self.naming = naming;
        let connected = self.adapter.power.connected_devices();
        self.indicators.entries.retain(|key, _entry| match key {
            BluetoothAdapterIndicatorKey::ConnectedPeripheral { address, name } => connected
                .iter()
                .any(|device| device.address == *address && device.name == *name),
            BluetoothAdapterIndicatorKey::AdapterRadio
            | BluetoothAdapterIndicatorKey::AdapterPower => true,
        });
        connected.iter().for_each(|device| {
            self.indicators.renew_quiet(
                &self.state,
                BluetoothAdapterIndicatorKey::ConnectedPeripheral {
                    address: device.address.clone(),
                    name: device.name.clone(),
                },
                ConnectedPeripheral::from(device.clone()),
            );
        });
    }

    fn input<'parent>(
        &'parent self,
        readings: BluetoothReadings<'parent>,
    ) -> BluetoothAdapterInput<'parent> {
        BluetoothAdapterInput {
            adapter: &self.adapter,
            naming: &self.naming,
            connected_controllers: readings.connected_controllers,
            reconnects: readings.reconnects,
            kernel_errors: readings.kernel_errors,
            discovery: readings.discovery,
            system_bus: &self.system_bus,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        readings: BluetoothReadings<'node>,
    ) -> Vec<MenuItem<'node, BluetoothAdapterMessage>> {
        self.indicators
            .menu_rows(self.input(readings), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        readings: BluetoothReadings<'node>,
    ) -> Element<'node, BluetoothAdapterMessage> {
        let input = self.input(readings);
        let icon = match placement {
            DrawPlacement::PanelItem => self.indicators.icon(
                BluetoothAdapterIndicatorKey::AdapterRadio,
                input,
                config,
                clock,
            ),
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => {
                IconGlyph::from(Phosphor::BluetoothConnected(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color)
            }
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self.indicators.value(
                    BluetoothAdapterIndicatorKey::AdapterRadio,
                    input,
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        readings: BluetoothReadings<'_>,
    ) -> CardOffer {
        let headline = NodeName::Named(
            BluetoothAdapterIndicatorKey::AdapterRadio
                .to_string()
                .into(),
        );
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(readings),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: BluetoothAdapterMessage,
        readings: BluetoothReadings<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BluetoothAdapterMessage> {
        match message {
            BluetoothAdapterMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = BluetoothAdapterInput {
                    adapter: &self.adapter,
                    naming: &self.naming,
                    connected_controllers: readings.connected_controllers,
                    reconnects: readings.reconnects,
                    kernel_errors: readings.kernel_errors,
                    discovery: readings.discovery,
                    system_bus: &self.system_bus,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            BluetoothAdapterMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
