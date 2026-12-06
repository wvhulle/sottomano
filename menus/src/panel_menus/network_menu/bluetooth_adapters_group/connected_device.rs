use std::{borrow::Cow, iter::once};

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionWidget, dictionary_table},
        input_report_sections::{KernelErrorListing, MeasuredReportTiming, ReportHealth},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    battery_power_profiles::upower_battery_state::ChargeStatus,
    network_connectivity::bluez_bluetooth::{
        BluetoothAdapter, ConnectedDevice, DeviceBattery, DeviceKind,
    },
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{BluetoothAdaptersGroup, BluetoothInteraction, BluetoothMessage};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Press},
    },
    panel_menus::{
        gaming_menu::gamepad_group::GamepadGroup,
        network_menu::bluetooth_adapters_group::{
            Bluetooth, reconnect_churn_counting::RECONNECT_HORIZON,
        },
    },
};

const SHORT_LABEL_CHARACTERS: usize = 8;
const CRITICAL_BATTERY_PERCENT: u8 = 10;
const LOW_BATTERY_PERCENT: u8 = 20;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputReports {
    NotStreamed,
    Streamed(MeasuredReportTiming),
}

pub struct ConnectedDeviceIndicator<'view> {
    pub device: &'view ConnectedDevice,
    pub short_label: String,
    pub recent_reconnects: usize,
    pub kernel_errors: Vec<&'view DeviceKernelError>,
    pub input_reports: InputReports,
}

fn leading_words(name: &str, word_count: usize) -> String {
    let words: Vec<&str> = name.split_whitespace().take(word_count).collect();
    words
        .join(" ")
        .chars()
        .take(SHORT_LABEL_CHARACTERS * word_count)
        .collect()
}

#[must_use]
pub fn short_label(device: &ConnectedDevice, siblings: &[ConnectedDevice]) -> String {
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

impl ConnectedDeviceIndicator<'_> {
    pub const PRESS_DOES: &'static str = "disconnect this device";

    fn battery_drain_to(&self, threshold_percent: u8) -> BatteryDrain {
        match self.device.battery {
            DeviceBattery::Reported {
                level_percent,
                charging,
            } if level_percent <= threshold_percent
                && !matches!(charging, ChargeStatus::Charging | ChargeStatus::Full) =>
            {
                BatteryDrain::BelowThreshold
            }
            DeviceBattery::Reported { .. } | DeviceBattery::Unreported => {
                BatteryDrain::AboveThreshold
            }
        }
    }

    fn connection_stability(&self) -> ConnectionStability {
        let lossy_reports = match self.input_reports {
            InputReports::Streamed(report_timing) => {
                report_timing.report_health() == ReportHealth::Degraded
            }
            InputReports::NotStreamed => false,
        };

        if lossy_reports || self.recent_reconnects > 0 || !self.kernel_errors.is_empty() {
            ConnectionStability::Unstable
        } else {
            ConnectionStability::Stable
        }
    }

    fn input_report_section(&self) -> Option<Section> {
        match self.input_reports {
            InputReports::Streamed(report_timing) => {
                Some(report_timing.report_section("Input reports, last 2 s"))
            }
            InputReports::NotStreamed => None,
        }
    }

    fn link_section(&self) -> Section {
        let horizon_minutes = RECONNECT_HORIZON.num_minutes();
        let reconnects = LabeledValue::new(
            format!("Reconnects, last {horizon_minutes} min"),
            Quantity::count(self.recent_reconnects),
        );
        let reconnects = if self.recent_reconnects > 0 {
            reconnects.level(Severity::Warning)
        } else {
            reconnects
        };
        Section::new("Link", dictionary_table([reconnects]))
    }

    fn battery_section(&self) -> Option<Section> {
        let DeviceBattery::Reported {
            level_percent,
            charging,
        } = self.device.battery
        else {
            return None;
        };
        Some(Section::new(
            "Battery",
            dictionary_table(
                once(LabeledValue::new(
                    "Level",
                    Quantity::whole_percent(level_percent),
                ))
                .chain(
                    charging_description(charging)
                        .map(|description| LabeledValue::new("Status", description)),
                ),
            ),
        ))
    }
}

impl ConnectedDeviceIndicator<'_> {
    #[must_use]
    pub fn hover_card(&self) -> Vec<Section> {
        [
            Some(Section::new(
                "Device",
                SectionWidget::paragraph(self.device.name.clone()),
            )),
            self.input_report_section(),
            Some(self.link_section()),
            KernelErrorListing {
                kernel_errors: &self.kernel_errors,
            }
            .section(),
            self.battery_section(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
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

impl BluetoothAdaptersGroup {
    pub(super) fn device_indicator<'view>(
        &'view self,
        device: &'view ConnectedDevice,
        siblings: &[ConnectedDevice],
        input_reports: InputReports,
        clock: Clock,
    ) -> ConnectedDeviceIndicator<'view> {
        ConnectedDeviceIndicator {
            device,
            short_label: short_label(device, siblings),
            recent_reconnects: self
                .reconnects
                .recent_reconnects(&device.address, clock.utc()),
            kernel_errors: unexpired_events(&self.kernel_errors, clock.wall)
                .filter(|error| device.kernel_devices.contains(&error.kernel_device))
                .collect(),
            input_reports,
        }
    }
}

pub struct ConnectedPeripheral<'model> {
    pub bluetooth_adapters: &'model BluetoothAdaptersGroup,
    pub adapter: &'model BluetoothAdapter,
    pub device: &'model ConnectedDevice,
    pub gamepad: &'model GamepadGroup,
}

impl<'model> ConnectedPeripheral<'model> {
    fn described(&self, clock: Clock) -> ConnectedDeviceIndicator<'model> {
        let input_reports = self
            .gamepad
            .report_timing_for_address(&self.device.address)
            .map_or(InputReports::NotStreamed, |timing| {
                InputReports::Streamed(MeasuredReportTiming::Measured(timing))
            });
        self.bluetooth_adapters.device_indicator(
            self.device,
            self.adapter.power.connected_devices(),
            input_reports,
            clock,
        )
    }
}

impl<'model> PanelNode<'model> for ConnectedPeripheral<'model> {
    type Message = BluetoothMessage;
    type Interaction = BluetoothInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(format!("{} {}", self.device.name, self.device.address).into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(kind_glyph(self.device.kind))
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<Section> {
        self.bluetooth_adapters
            .bluetooth
            .hover_card_with(self.described(clock).hover_card())
    }
}

impl<'model> Indicator<'model> for ConnectedPeripheral<'model> {
    type Reading = Bluetooth;

    fn reading(&self) -> Held<'model, Bluetooth> {
        Held::from(&self.bluetooth_adapters.bluetooth)
    }

    fn readout(
        &self,
        _bluetooth: &'model Bluetooth,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        let described = self.described(clock);
        IndicatorReadout {
            label: if described.short_label.is_empty() {
                ReadoutLabel::Unlabeled
            } else {
                ReadoutLabel::Labeled(described.short_label.clone())
            },
            gauge: match self.device.battery {
                DeviceBattery::Reported { level_percent, .. } => {
                    let fill = percent_fill(i64::from(level_percent));
                    ReadoutGauge::Gauged { fill, live: fill }
                }
                DeviceBattery::Unreported => ReadoutGauge::Ungauged,
            },
            badge: ReadoutBadge::Unbadged,
        }
    }

    fn alert(
        &self,
        _bluetooth: &'model Bluetooth,
        _config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        let described = self.described(clock);
        IndicatorAlert::new(
            Cow::from(&self.name()),
            if described.battery_drain_to(CRITICAL_BATTERY_PERCENT) == BatteryDrain::BelowThreshold
            {
                StatusLook {
                    severity: Severity::Critical,
                    ..StatusLook::default()
                }
            } else if described.battery_drain_to(LOW_BATTERY_PERCENT)
                == BatteryDrain::BelowThreshold
                || described.connection_stability() == ConnectionStability::Unstable
            {
                StatusLook {
                    severity: Severity::Warning,
                    ..StatusLook::default()
                }
            } else {
                StatusLook::default()
            },
        )
    }

    fn pressed(
        &self,
        _bluetooth: &'model Bluetooth,
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, BluetoothInteraction> {
        match gesture {
            MouseGesture::LeftClick => Press::Does {
                does: ConnectedDeviceIndicator::PRESS_DOES,
                interaction: BluetoothInteraction::Disconnect(self.device.object_path.clone()),
            },
            MouseGesture::MiddleClick | MouseGesture::RightClick | MouseGesture::Scroll => {
                Press::Inert
            }
        }
    }
}
