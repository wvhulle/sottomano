use std::iter::once;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::{
    gamepad_steer_properties::{MeasuredReportTiming, ReportHealth},
    group_indicators::{
        gauge::{Gauge, percent_fill},
        node_tree::{
            BusLink, CardedNode, DrawPlacement, GestureResponse, GroupState, IndicatorState,
            NodeAction, NodeGesture, NodeGestures, NodeStateMessage, PanelItem, PanelNode,
        },
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::logged_failure_task, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        input_report_sections::{
            KernelErrorListing, KernelErrorSpan, ListedKernelError, ReportTimingListing,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_commands::network_connectivity::bluez_bluetooth_commands::disconnect_bluetooth_device;
use sottomano_system_readings::{
    battery_power_profiles::upower_battery_state::ChargeStatus,
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::{ConnectedDevice, DeviceBattery, DeviceKind},
    system_protocol_clients::{dbus_desktop_buses::SystemBus, journal_follow::unexpired_events},
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{
    Config,
    percentage::Percentage,
    severity::{Severity, SeverityLimits},
};
use uom::si::f64::Ratio;

use super::{
    bluetooth_adapter::BluetoothAdapterRowFromParent,
    reconnect_churn_counting::{RECONNECT_HORIZON, ReconnectHistory},
};
use crate::network_menu::discovery_freshness::DiscoveryFreshness;

const SHORT_LABEL_CHARACTERS: usize = 8;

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

fn leading_words(name: &str, word_count: usize) -> String {
    let words: Vec<&str> = name.split_whitespace().take(word_count).collect();
    words
        .join(" ")
        .chars()
        .take(SHORT_LABEL_CHARACTERS * word_count)
        .collect()
}

fn short_label(device: &ConnectedDevice, siblings: &[ConnectedDevice]) -> String {
    let first_word = leading_words(&device.name, 1);
    let sharing_first_word = siblings
        .iter()
        .filter(|sibling| leading_words(&sibling.name, 1) == first_word)
        .count();
    if sharing_first_word > 1 {
        leading_words(&device.name, 2)
    } else {
        first_word
    }
}

fn kind_glyph(kind: DeviceKind) -> IconGlyph {
    match kind {
        DeviceKind::Gamepad => Phosphor::GameController(Weight::Regular).into(),
        DeviceKind::Headset => Phosphor::Headset(Weight::Regular).into(),
        DeviceKind::Headphones => Phosphor::Headphones(Weight::Regular).into(),
        DeviceKind::Speaker => Phosphor::SpeakerHigh(Weight::Regular).into(),
        DeviceKind::Keyboard => Phosphor::Keyboard(Weight::Regular).into(),
        DeviceKind::Mouse => Phosphor::Mouse(Weight::Regular).into(),
        DeviceKind::Tablet => Phosphor::DeviceTablet(Weight::Regular).into(),
        DeviceKind::Phone => Phosphor::DeviceMobile(Weight::Regular).into(),
        DeviceKind::Computer => Phosphor::Laptop(Weight::Regular).into(),
        DeviceKind::Unclassified => Phosphor::Devices(Weight::Regular).into(),
    }
}

fn charging_description(charging: ChargeStatus) -> Option<&'static str> {
    match charging {
        ChargeStatus::Unreported => None,
        ChargeStatus::Charging => Some("charging"),
        ChargeStatus::Discharging => Some("discharging"),
        ChargeStatus::NotCharging => Some("not charging"),
        ChargeStatus::Full => Some("full"),
    }
}

#[derive(Clone, Copy)]
pub struct PeripheralRowFromParent<'parent> {
    pub row_input: BluetoothAdapterRowFromParent<'parent>,
    pub connected_controllers: &'parent LatestSourceValue<ConnectedControllersSource>,
    pub reconnects: &'parent ReconnectHistory,
}

pub struct ConnectedPeripheral {
    pub system_bus: BusLink<SystemBus>,
    pub device: ConnectedDevice,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum ConnectedPeripheralMessage {
    Disconnect,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for ConnectedPeripheralMessage {
    fn from(message: NodeStateMessage) -> Self {
        ConnectedPeripheralMessage::State(message)
    }
}

impl ConnectedPeripheral {
    pub fn row_name(device: &ConnectedDevice) -> NodeName {
        NodeName::Named(format!("{} {}", device.name, device.address).into())
    }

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
        row_input: BluetoothAdapterRowFromParent<'row_input>,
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
        input: PeripheralRowFromParent<'_>,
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
            || !self.kernel_errors(input.row_input, clock).is_empty()
        {
            ConnectionStability::Unstable
        } else {
            ConnectionStability::Stable
        }
    }

    fn status_look(
        &self,
        input: PeripheralRowFromParent<'_>,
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

    fn icon_view<'node>(
        &self,
        config: &Config,
        input: PeripheralRowFromParent<'_>,
        clock: Clock,
    ) -> Element<'node, ConnectedPeripheralMessage> {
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

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        input: PeripheralRowFromParent<'node>,
        clock: Clock,
    ) -> Element<'node, ConnectedPeripheralMessage> {
        let look = self.status_look(
            input,
            config.panel_menus.network.bluetooth.device_battery,
            clock,
        );
        let row_input = input.row_input;
        DiscoveryFreshness::from(row_input.discovery)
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
                    let label = short_label(device, row_input.adapter.power.connected_devices());
                    if label.is_empty() {
                        Space::new().into()
                    } else {
                        panel_text(&config.theme.font, label).into()
                    }
                }
            })
    }
}

impl PanelNode for ConnectedPeripheral {
    type Message = ConnectedPeripheralMessage;
    type FromParent<'parent> = PeripheralRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        _from_parent: Self::FromParent<'node>,
    ) -> NodeGestures<'node, ConnectedPeripheralMessage> {
        NodeGestures {
            gestures: vec![NodeGesture {
                gesture: MouseGesture::LeftClick,
                does: "disconnect this device".into(),
                response: GestureResponse::Sends(ConnectedPeripheralMessage::Disconnect),
            }],
        }
    }

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, ConnectedPeripheralMessage> {
        let gestures = self.gestures(config, from_parent);
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => gestures
                .menu_row(MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |_engagement| self.icon_view(config, from_parent, clock))
                        .value(self.value_view(config, from_parent, clock))
                        .toggles(self.state.toggles(config, parent_state)),
                ))
                .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(
                row![
                    self.icon_view(config, from_parent, clock),
                    self.value_view(config, from_parent, clock)
                ]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
            )
            .pressed_by(gestures)
            .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent, clock),
        }
    }

    fn update(
        &mut self,
        message: ConnectedPeripheralMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<ConnectedPeripheralMessage> {
        match message {
            ConnectedPeripheralMessage::Disconnect => {
                let BusLink::Connected(system_bus) = &self.system_bus else {
                    return NodeAction::None;
                };
                logged_failure_task(
                    "disconnect Bluetooth device".to_owned(),
                    disconnect_bluetooth_device(
                        system_bus.clone(),
                        self.device.object_path.clone(),
                    ),
                )
                .into()
            }
            ConnectedPeripheralMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.state.update(message, parent_state)
            }
        }
    }
}

impl CardedNode for ConnectedPeripheral {
    fn name(&self) -> NodeName {
        Self::row_name(&self.device)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections: Vec<Section> = {
            let input_reports = match self.input_reports(from_parent.connected_controllers) {
                InputReports::Streamed(report_timing) => {
                    vec![
                        from_parent
                            .connected_controllers
                            .titled_section("Input reports, last 2 s", |_| {
                                ReportTimingListing { report_timing }.body()
                            }),
                    ]
                }
                InputReports::NotStreamed => Vec::new(),
            };
            let recent_reconnects = self.recent_reconnects(from_parent.reconnects, clock);
            let reconnects = LabeledValue::new(
                format!("Reconnects, last {} min", RECONNECT_HORIZON.num_minutes()),
                Quantity::count(recent_reconnects),
            );
            let reconnects = if recent_reconnects > 0 {
                reconnects.level(Severity::Warning)
            } else {
                reconnects
            };
            let kernel_errors = self.kernel_errors(from_parent.row_input, clock);
            let battery = match self.device.battery {
                DeviceBattery::Reported {
                    level_percent,
                    charging,
                } => vec![
                    from_parent
                        .row_input
                        .discovery
                        .titled_section("Battery", |_| {
                            SectionBody::from(dictionary_table(
                                once(LabeledValue::new(
                                    "Level",
                                    Quantity::whole_percent(level_percent),
                                ))
                                .chain(
                                    charging_description(charging).map(|description| {
                                        LabeledValue::new("Status", description)
                                    }),
                                ),
                            ))
                        }),
                ],
                DeviceBattery::Unreported => Vec::new(),
            };
            (!self.device.name.is_empty())
                .then(|| {
                    from_parent
                        .row_input
                        .discovery
                        .titled_section("Device", |_| SectionBody {
                            caption: Caption::Uncaptioned,
                            content: SectionContent::Paragraph(self.device.name.clone()),
                        })
                })
                .into_iter()
                .chain(input_reports)
                .chain(
                    [from_parent.row_input.discovery.titled_section("Link", |_| {
                        SectionBody::from(dictionary_table([reconnects]))
                    })],
                )
                .chain([from_parent.row_input.kernel_errors.titled_section(
                    "Kernel messages",
                    |_| {
                        KernelErrorListing {
                            span: KernelErrorSpan::LastTenMinutes,
                            kernel_errors: kernel_errors
                                .iter()
                                .copied()
                                .map(ListedKernelError::from)
                                .collect(),
                        }
                        .body()
                    },
                )])
                .chain(battery)
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
