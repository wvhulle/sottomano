use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, ListedIndicator, NodeAction, NodeGestures,
    NodeStateMessage, group_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::bluetooth_adapter_indicators::BluetoothAdapterIndicatorKey,
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::{
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::{BluetoothAdapter, BluetoothSource, DeviceKind},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelErrorsSource,
};
use sottomano_toml_config::Config;

use super::{
    adapter_power::AdapterPowerControl,
    adapter_radio::{AdapterNaming, AdapterRadio, adapter_naming},
    connected_device::ConnectedPeripheral,
    peripheral_labels::kind_glyph,
    reconnect_churn_counting::ReconnectHistory,
};
use crate::network_menu::{NetworkInput, NetworkMenu, menu_routing::NetworkMenuMessage};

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
    pub indicators:
        BTreeMap<BluetoothAdapterIndicatorKey, Box<dyn IndicatorNode<BluetoothAdapterGroup>>>,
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
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for BluetoothAdapterGroup {
    type ChildKey = BluetoothAdapterIndicatorKey;
    type Child = dyn IndicatorNode<BluetoothAdapterGroup>;
    type ChildMessage = BluetoothIndicatorMessage;
    type ChildInput<'parent> = BluetoothAdapterInput<'parent>;
    type Message = BluetoothAdapterMessage;

    fn child_keys(&self) -> impl Iterator<Item = BluetoothAdapterIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for BluetoothAdapterGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&adapter_group_title(&self.naming))
    }
}

impl BluetoothAdapterGroup {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::BluetoothConnected(Weight::Regular).into()
    }

    pub(crate) fn listed_indicators()
    -> BTreeMap<BluetoothAdapterIndicatorKey, Box<dyn IndicatorNode<BluetoothAdapterGroup>>> {
        let indicators: [(
            BluetoothAdapterIndicatorKey,
            Box<dyn IndicatorNode<BluetoothAdapterGroup>>,
        ); 2] = [
            (
                BluetoothAdapterIndicatorKey::AdapterRadio,
                Box::new(AdapterRadio::default()),
            ),
            (
                BluetoothAdapterIndicatorKey::AdapterPower,
                Box::new(AdapterPowerControl::default()),
            ),
        ];
        BTreeMap::from(indicators)
    }

    #[must_use]
    pub fn new(
        adapter: BluetoothAdapter,
        naming: AdapterNaming,
        system_bus: &BusLink<SystemBus>,
    ) -> Self {
        let state = GroupState::default();
        Self {
            adapter,
            naming,
            indicators: Self::listed_indicators(),
            state,
            system_bus: system_bus.clone(),
        }
    }

    pub fn renew(
        &mut self,
        group_key: &NetworkGroupKey,
        adapter: BluetoothAdapter,
        naming: AdapterNaming,
    ) {
        self.adapter = adapter;
        self.naming = naming;
        let connected = self.adapter.power.connected_devices();
        self.indicators.retain(|key, _entry| match key {
            BluetoothAdapterIndicatorKey::ConnectedPeripheral { address, name } => connected
                .iter()
                .any(|device| device.address == *address && device.name == *name),
            BluetoothAdapterIndicatorKey::AdapterRadio
            | BluetoothAdapterIndicatorKey::AdapterPower => true,
        });
        connected.iter().for_each(|device| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    BluetoothAdapterIndicatorKey::ConnectedPeripheral {
                        address: device.address.clone(),
                        name: device.name.clone(),
                    },
                    Box::new(ConnectedPeripheral::from(device.clone())),
                ),
                group_key,
                &self.state,
            );
        });
    }
}

impl GroupNode for BluetoothAdapterGroup {
    type Parent = NetworkMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                kind_glyph(DeviceKind::Unclassified),
                "Each connected device",
                ConnectedPeripheral::listed_sections(),
            )
            .pressed(&ConnectedPeripheral::listed_presses()),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn parent_reading_changed(
        &mut self,
        group_key: &NetworkGroupKey,
        input: NetworkInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<BluetoothAdapterMessage> {
        if let Some(bluetooth) = input.readings.bluetooth.get()
            && let Some(adapter) = bluetooth
                .adapters
                .iter()
                .find(|adapter| adapter.controller_name == self.adapter.controller_name)
        {
            self.renew(
                group_key,
                adapter.clone(),
                adapter_naming(bluetooth, adapter),
            );
        }
        NodeAction::None
    }

    fn child_input<'node>(&'node self, input: NetworkInput<'node>) -> BluetoothAdapterInput<'node> {
        let readings = BluetoothReadings {
            connected_controllers: input.connected_controllers,
            reconnects: &input.readings.reconnects,
            kernel_errors: &input.readings.kernel_errors,
            discovery: &input.readings.bluetooth,
        };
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

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        let icon = match placement {
            DrawPlacement::PanelItem => self[BluetoothAdapterIndicatorKey::AdapterRadio]
                .headline_icon(
                    BluetoothAdapterIndicatorKey::AdapterRadio,
                    input,
                    config,
                    clock,
                ),
            DrawPlacement::GroupRow(_)
            | DrawPlacement::IndicatorRow(_)
            | DrawPlacement::Handle(_) => self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
        };
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: self[BluetoothAdapterIndicatorKey::AdapterRadio].headline_value(
                BluetoothAdapterIndicatorKey::AdapterRadio,
                input,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[BluetoothAdapterIndicatorKey::AdapterRadio].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        group_key: &NetworkGroupKey,
        message: BluetoothAdapterMessage,
        input: NetworkInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BluetoothAdapterMessage> {
        let readings = BluetoothReadings {
            connected_controllers: input.connected_controllers,
            reconnects: &input.readings.reconnects,
            kernel_errors: &input.readings.kernel_errors,
            discovery: &input.readings.bluetooth,
        };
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
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            BluetoothAdapterMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: NetworkInput<'_>,
        _config: &Config,
    ) -> Subscription<BluetoothAdapterMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<NetworkGroupKey, BluetoothAdapterMessage>> for NetworkMenuMessage {
    fn from(keyed: KeyedGroupMessage<NetworkGroupKey, BluetoothAdapterMessage>) -> Self {
        let NetworkGroupKey::BluetoothAdapter(controller_name) = keyed.key else {
            unreachable!("only a Bluetooth adapter sends Bluetooth adapter messages")
        };
        NetworkMenuMessage::BluetoothAdapter(controller_name, keyed.message)
    }
}

impl TryFrom<NetworkMenuMessage> for BluetoothAdapterMessage {
    type Error = NetworkMenuMessage;

    fn try_from(message: NetworkMenuMessage) -> Result<Self, NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::BluetoothAdapter(_controller_name, message) => Ok(message),
            other => Err(other),
        }
    }
}
