use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    iter::once,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::{
    gamepad_steer_properties::{MeasuredReportTiming, ReportHealth},
    group_indicators::{
        gauge::{Gauge, percent_fill},
        node_tree::{
            BusLink, ChildEvent, ChildState, GestureResponse, IndexedIndicator, IndicatorNode,
            IndicatorState, NodeAction, Presence, PressStates, SectionNode,
            press_states::{PressNode, PressOffer},
        },
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        input_report_sections::ReportTimingListing,
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_device;
use sottomano_system_readings::{
    battery_power_profiles::upower_battery_state::ChargeStatus,
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::{ConnectedDevice, DeviceBattery},
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    severity::{Severity, SeverityLimits},
};
use uom::si::f64::Ratio;

use super::{
    adapter_radio::kernel_message_section,
    bluetooth_adapter::{BluetoothAdapterGroup, BluetoothAdapterInput, BluetoothIndicatorMessage},
    peripheral_labels::{charging_description, kind_glyph, short_label},
    reconnect_churn_counting::{RECONNECT_HORIZON, ReconnectHistory},
};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

#[derive(Debug, Clone, Copy, PartialEq)]
enum InputReports {
    NotStreamed,
    Streamed(MeasuredReportTiming),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConnectionStability {
    Unstable,
    Stable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BatteryDrain {
    BelowThreshold,
    AboveThreshold,
}

pub struct ConnectedPeripheral {
    pub device: ConnectedDevice,
}

impl ConnectedPeripheral {
    fn recent_reconnects(&self, reconnects: &ReconnectHistory, clock: Clock) -> usize {
        reconnects.recent_reconnects(&self.device.address, clock.utc())
    }

    fn input_reports(
        &self,
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
    ) -> InputReports {
        match connected_controllers
            .get()
            .and_then(|controllers| controllers.report_timing_for_address(&self.device.address))
        {
            Some(timing) => InputReports::Streamed(MeasuredReportTiming::Measured(timing)),
            None => InputReports::NotStreamed,
        }
    }

    fn kernel_errors<'row_input>(
        &self,
        row_input: BluetoothAdapterInput<'row_input>,
        clock: Clock,
    ) -> Vec<&'row_input DeviceKernelError> {
        unexpired_events(
            row_input
                .kernel_errors
                .get()
                .map_or(&[][..], |kernel_errors| kernel_errors.errors.as_slice()),
            clock.wall,
        )
        .filter(|error| self.device.kernel_devices.contains(&error.kernel_device))
        .collect()
    }

    fn battery_drain_to(&self, threshold: Percentage) -> BatteryDrain {
        match self.device.battery {
            DeviceBattery::Reported {
                level_percent,
                charging,
            } if percent_fill(i64::from(level_percent)) <= Ratio::from(threshold)
                && !matches!(charging, ChargeStatus::Charging | ChargeStatus::Full) =>
            {
                BatteryDrain::BelowThreshold
            }
            DeviceBattery::Reported { .. } | DeviceBattery::Unreported => {
                BatteryDrain::AboveThreshold
            }
        }
    }

    fn connection_stability(
        &self,
        input: BluetoothAdapterInput<'_>,
        clock: Clock,
    ) -> ConnectionStability {
        let lossy_reports = match self.input_reports(input.connected_controllers) {
            InputReports::Streamed(report_timing) => {
                report_timing.report_health() == ReportHealth::Degraded
            }
            InputReports::NotStreamed => false,
        };
        if lossy_reports
            || self.recent_reconnects(input.reconnects, clock) > 0
            || !self.kernel_errors(input, clock).is_empty()
        {
            ConnectionStability::Unstable
        } else {
            ConnectionStability::Stable
        }
    }

    fn status_look(
        &self,
        input: BluetoothAdapterInput<'_>,
        device_battery: SeverityLimits<Percentage>,
        clock: Clock,
    ) -> StatusLook {
        let severity =
            if self.battery_drain_to(device_battery.critical) == BatteryDrain::BelowThreshold {
                Severity::Critical
            } else if self.battery_drain_to(device_battery.warning) == BatteryDrain::BelowThreshold
                || self.connection_stability(input, clock) == ConnectionStability::Unstable
            {
                Severity::Warning
            } else {
                Severity::Normal
            };
        StatusLook {
            severity,
            ..StatusLook::default()
        }
    }

    fn input_reports_section(&self, input: BluetoothAdapterInput<'_>) -> SectionBody {
        match self.input_reports(input.connected_controllers) {
            InputReports::Streamed(report_timing) => ReportTimingListing { report_timing }.body(),
            InputReports::NotStreamed => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no input reports".into()),
            },
        }
    }

    fn link_section(&self, input: BluetoothAdapterInput<'_>, clock: Clock) -> SectionBody {
        let recent_reconnects = self.recent_reconnects(input.reconnects, clock);
        let reconnects = LabeledValue::new(
            format!("Reconnects, last {} min", RECONNECT_HORIZON.num_minutes()),
            Quantity::count(recent_reconnects),
        );
        SectionBody::from(dictionary_table([if recent_reconnects > 0 {
            reconnects.level(Severity::Warning)
        } else {
            reconnects
        }]))
    }

    fn battery_section(&self) -> SectionBody {
        match self.device.battery {
            DeviceBattery::Reported {
                level_percent,
                charging,
            } => SectionBody::from(dictionary_table(
                once(LabeledValue::new(
                    "Level",
                    Quantity::whole_percent(level_percent),
                ))
                .chain(
                    charging_description(charging)
                        .map(|description| LabeledValue::new("Status", description)),
                ),
            )),
            DeviceBattery::Unreported => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no battery level reported".into()),
            },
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

pub fn connected_peripheral_indicator(
    device: ConnectedDevice,
) -> IndexedIndicator<ConnectedPeripheral, ConnectedPeripheralSection, (), BluetoothAdapterGroup> {
    IndexedIndicator {
        node: ConnectedPeripheral { device },
        sections: BTreeMap::from([
            (
                ConnectedPeripheralSection::Device,
                SectionNode::<ConnectedPeripheral, BluetoothAdapterGroup> {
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
                SectionNode::<ConnectedPeripheral, BluetoothAdapterGroup> {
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
                SectionNode::<ConnectedPeripheral, BluetoothAdapterGroup>::listed(
                    "Link",
                    |node, input, _config, clock| {
                        input.discovery.section(|_| node.link_section(input, clock))
                    },
                ),
            ),
            (
                ConnectedPeripheralSection::KernelMessages,
                SectionNode::<ConnectedPeripheral, BluetoothAdapterGroup>::listed(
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
                SectionNode::<ConnectedPeripheral, BluetoothAdapterGroup> {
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
        ]),
        press_states: PressStates {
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
        },
    }
}

impl Display for ConnectedPeripheral {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.device.name, self.device.address)
    }
}

impl IndicatorNode<BluetoothAdapterGroup> for ConnectedPeripheral {
    fn icon<'node>(
        &'node self,
        input: BluetoothAdapterInput<'node>,
        _state: &IndicatorState,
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
        _state: &IndicatorState,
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
        _state: &mut ChildState,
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
}
