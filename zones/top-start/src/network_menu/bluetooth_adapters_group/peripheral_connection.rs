use std::iter::once;

use sottomano_panel_nodes::{
    gamepad_steer_properties::{MeasuredReportTiming, ReportHealth},
    group_indicators::gauge::percent_fill,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        input_report_sections::ReportTimingListing,
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    battery_power_profiles::upower_battery_state::ChargeStatus,
    gamepad_steer_properties::ConnectedControllersSource,
    network_connectivity::bluez_bluetooth::DeviceBattery,
    system_protocol_clients::journal_follow::unexpired_events,
    systemd_units_journal::journal_device_kernel_errors::DeviceKernelError,
};
use sottomano_toml_config::{
    percentage::Percentage,
    severity::{Severity, SeverityLimits},
};
use uom::si::f64::Ratio;

use super::{
    bluetooth_adapter::BluetoothAdapterInput,
    connected_device::ConnectedPeripheral,
    peripheral_labels::charging_description,
    reconnect_churn_counting::{RECONNECT_HORIZON, ReconnectHistory},
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum InputReports {
    NotStreamed,
    Streamed(MeasuredReportTiming),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ConnectionStability {
    Unstable,
    Stable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BatteryDrain {
    BelowThreshold,
    AboveThreshold,
}

impl ConnectedPeripheral {
    pub(super) fn recent_reconnects(&self, reconnects: &ReconnectHistory, clock: Clock) -> usize {
        reconnects.recent_reconnects(&self.device.address, clock.utc())
    }

    pub(super) fn input_reports(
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

    pub(super) fn kernel_errors<'row_input>(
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

    pub(super) fn battery_drain_to(&self, threshold: Percentage) -> BatteryDrain {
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

    pub(super) fn connection_stability(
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

    pub(super) fn status_look(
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

    pub(super) fn input_reports_section(&self, input: BluetoothAdapterInput<'_>) -> SectionBody {
        match self.input_reports(input.connected_controllers) {
            InputReports::Streamed(report_timing) => ReportTimingListing { report_timing }.body(),
            InputReports::NotStreamed => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no input reports".into()),
            },
        }
    }

    pub(super) fn link_section(
        &self,
        input: BluetoothAdapterInput<'_>,
        clock: Clock,
    ) -> SectionBody {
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

    pub(super) fn battery_section(&self) -> SectionBody {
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
