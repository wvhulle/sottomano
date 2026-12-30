use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{
        BusLink, ChildEvent, ChildState, GestureResponse, IndicatorNode, NodeAction, NodeGestures,
        Presence, PressStates, SectionNode,
        panel_node::PanelNode,
        press_states::{PressNode, PressOffer},
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::{
        MouseGesture,
        hover_card_body::{Caption, SectionBody, SectionContent},
    },
    shell_theme::{engaged_looks::status_glyph, themed_text::panel_text},
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_device;
use sottomano_system_readings::network_connectivity::bluez_bluetooth::{
    ConnectedDevice, DeviceBattery,
};
use sottomano_toml_config::Config;

use super::{
    adapter_radio::kernel_message_section,
    bluetooth_adapter::{BluetoothAdapterGroup, BluetoothAdapterInput, BluetoothIndicatorMessage},
    peripheral_connection::InputReports,
    peripheral_labels::{kind_glyph, short_label},
};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

pub struct ConnectedPeripheral {
    pub state: ChildState,
    pub device: ConnectedDevice,
    pub sections: BTreeMap<ConnectedPeripheralSection, SectionNode<ConnectedPeripheral>>,
    pub press_states: PressStates<ConnectedPeripheral, ()>,
}

impl ConnectedPeripheral {
    pub(crate) fn listed_sections()
    -> BTreeMap<ConnectedPeripheralSection, SectionNode<ConnectedPeripheral>> {
        BTreeMap::from([
            (
                ConnectedPeripheralSection::Device,
                SectionNode::<ConnectedPeripheral> {
                    title: "Device",
                    presence: |node, _input| {
                        if node.device.name.is_empty() {
                            Presence::Unlisted
                        } else {
                            Presence::Listed
                        }
                    },
                    draw: |node, input, _config, _clock| {
                        input.discovery.section(|_| SectionBody {
                            caption: Caption::Uncaptioned,
                            content: SectionContent::Paragraph(node.device.name.clone()),
                        })
                    },
                },
            ),
            (
                ConnectedPeripheralSection::InputReports,
                SectionNode::<ConnectedPeripheral> {
                    title: "Input reports, last 2 s",
                    presence: |node, input| match node.input_reports(input.connected_controllers) {
                        InputReports::Streamed(_) => Presence::Listed,
                        InputReports::NotStreamed => Presence::Unlisted,
                    },
                    draw: |node, input, _config, _clock| {
                        input
                            .connected_controllers
                            .section(|_| node.input_reports_section(input))
                    },
                },
            ),
            (
                ConnectedPeripheralSection::Link,
                SectionNode::<ConnectedPeripheral>::listed(
                    "Link",
                    |node, input, _config, clock| {
                        input.discovery.section(|_| node.link_section(input, clock))
                    },
                ),
            ),
            (
                ConnectedPeripheralSection::KernelMessages,
                SectionNode::<ConnectedPeripheral>::listed(
                    "Kernel messages",
                    |node, input, _config, clock| {
                        input
                            .kernel_errors
                            .section(|_| kernel_message_section(&node.kernel_errors(input, clock)))
                    },
                ),
            ),
            (
                ConnectedPeripheralSection::Battery,
                SectionNode::<ConnectedPeripheral> {
                    title: "Battery",
                    presence: |node, _input| match node.device.battery {
                        DeviceBattery::Reported { .. } => Presence::Listed,
                        DeviceBattery::Unreported => Presence::Unlisted,
                    },
                    draw: |node, input, _config, _clock| {
                        input.discovery.section(|_| node.battery_section())
                    },
                },
            ),
        ])
    }

    pub(crate) fn listed_presses() -> PressStates<ConnectedPeripheral, ()> {
        PressStates {
            current: |_node, _input| PressOffer::Offered(()),
            presses: BTreeMap::from([(
                (),
                vec![PressNode {
                    gesture: MouseGesture::LeftClick,
                    does: "disconnect this device",
                    respond: |_node, (), _input, _config| {
                        GestureResponse::Sends(BluetoothIndicatorMessage::DisconnectPressed)
                    },
                }],
            )]),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConnectedPeripheralSection {
    Device,
    InputReports,
    Link,
    KernelMessages,
    Battery,
}

impl From<ConnectedDevice> for ConnectedPeripheral {
    fn from(device: ConnectedDevice) -> Self {
        Self {
            state: ChildState::default(),
            device,
            sections: Self::listed_sections(),
            press_states: Self::listed_presses(),
        }
    }
}

impl Display for ConnectedPeripheral {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.device.name, self.device.address)
    }
}

impl Index<ConnectedPeripheralSection> for ConnectedPeripheral {
    type Output = SectionNode<ConnectedPeripheral>;

    fn index(&self, section: ConnectedPeripheralSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ConnectedPeripheral {
    type ChildKey = ConnectedPeripheralSection;
    type Child = SectionNode<ConnectedPeripheral>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = BluetoothAdapterInput<'parent>;
    type Message = BluetoothIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = ConnectedPeripheralSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<BluetoothAdapterGroup> for ConnectedPeripheral {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        kind_glyph(self.device.kind)
    }

    fn icon<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, BluetoothIndicatorMessage> {
        status_glyph(
            kind_glyph(self.device.kind),
            self.status_look(
                input,
                config.panel_menus.network.bluetooth.device_battery,
                clock,
            ),
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, BluetoothIndicatorMessage> {
        ControlledValue::Uncontrolled({
            let look = self.status_look(
                input,
                config.panel_menus.network.bluetooth.device_battery,
                clock,
            );
            DiscoveryFreshness::from(input.discovery)
                .value(&self.device)
                .view(config, move |device| match device.battery {
                    DeviceBattery::Reported { level_percent, .. } => Gauge::new(
                        percent_fill(i64::from(level_percent)),
                        look,
                        config.theme.font.icon_size_px,
                        config.theme.line_widths.fill_gauges,
                    )
                    .into(),
                    DeviceBattery::Unreported => {
                        let label = short_label(device, input.adapter.power.connected_devices());
                        if label.is_empty() {
                            Space::new().into()
                        } else {
                            panel_text(&config.theme.font, label).into()
                        }
                    }
                })
        })
    }

    fn update(
        &mut self,
        message: BluetoothIndicatorMessage,
        input: BluetoothAdapterInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<BluetoothIndicatorMessage>> {
        let BusLink::Connected(system_bus) = input.system_bus else {
            return NodeAction::None;
        };
        match message {
            BluetoothIndicatorMessage::DisconnectPressed => logged_failure_task(
                "disconnect Bluetooth device".to_owned(),
                disconnect_bluetooth_device(system_bus.clone(), self.device.object_path.clone()),
            )
            .into(),
            BluetoothIndicatorMessage::PowerToggled => NodeAction::None,
        }
    }

    fn gestures<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, BluetoothIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
