use maud::html;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{SeverityToast, ToastBody},
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::temperature_thresholds::celsius_text,
    disk_storage::{
        block_filesystem_mounts::KernelDevice,
        drive_temperature_health::{DriveHealth, DriveTemperature, MissingSensor},
        filesystem_device_errors::DeviceErrors,
    },
};
use sottomano_toml_config::severity::{Crossing, Severity, SeverityLimits};

use super::{DriveInteraction, DriveSource, PhysicalDiskSamples, PhysicalDriveGroup};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

const TOLERATED_IO_ERRORS: u64 = 0;

pub(crate) fn drive_health_alert(health: &DriveHealth) -> IndicatorAlert {
    let io_errors: u64 = health.errors.iter().map(DeviceErrors::total).sum();
    let error_level = if Crossing::Above.past(&io_errors, &TOLERATED_IO_ERRORS) {
        Severity::Critical
    } else {
        Severity::Normal
    };
    let body = match health.temperature.current() {
        Some(temperature) => ToastBody::from(html! { (celsius_text(temperature)) }),
        None => ToastBody::Bodiless,
    };
    let thresholds = health.temperature_thresholds();
    let temperature_rule = |alert: IndicatorAlert| match health.temperature {
        DriveTemperature::Reported { .. } => alert
            .limited_by(
                Crossing::Above,
                &SeverityLimits::from(thresholds),
                |limit| celsius_text(*limit),
            )
            .noting_critical(&format!("({})", thresholds.basis.text(thresholds.critical))),
        DriveTemperature::Unreported(_) => alert,
    };
    temperature_rule(IndicatorAlert::of_severity(
        DriveHealth::NAME,
        health.temperature_level().max(error_level),
    ))
    .critical_past(Crossing::Above, &TOLERATED_IO_ERRORS, |errors| {
        format!("{errors} I/O errors")
    })
    .also_from_menu_handle()
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "Drive needs attention").with_body(body),
    )
}

pub(crate) fn drive_health_indicator(health: &DriveHealth) -> GroupIndicator<'_> {
    let label = match health.temperature.current() {
        Some(temperature) => ReadoutLabel::Labeled(celsius_text(temperature)),
        None => ReadoutLabel::Unlabeled,
    };
    GroupIndicator::glyph_only(
        DriveHealth::NAME,
        Phosphor::Thermometer(Weight::Regular).into(),
    )
    .with_alert(drive_health_alert(health))
    .with_readout(IndicatorReadout {
        label,
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_hover_card(Box::new(move |_| drive_health_hover_card(health)))
}

pub(crate) fn drive_health_hover_card(health: &DriveHealth) -> Vec<Section> {
    let temperature_cell = match health.temperature {
        DriveTemperature::Reported { current, .. } => Quantity::temperature(current).into(),
        DriveTemperature::Unreported(MissingSensor::DrivetempNotLoaded) => {
            ValueCell::from("load the drivetemp kernel module")
        }
        DriveTemperature::Unreported(MissingSensor::NotExposed) => {
            ValueCell::from("not reported by the drive")
        }
    };
    let summary = Section::new(
        "Temperature",
        dictionary_table([
            LabeledValue::new("Drive", health.device_name.as_str()),
            LabeledValue::new("Temperature", temperature_cell),
        ]),
    );
    [summary, Section::from(health)]
        .into_iter()
        .chain(health.errors.iter().map(|errors| {
            Section::new(
                format!("I/O errors on {}", errors.counted_on),
                dictionary_table(error_entries(errors)),
            )
        }))
        .collect()
}

fn error_entries(errors: &DeviceErrors) -> Vec<LabeledValue> {
    if errors.total() == 0 {
        return vec![LabeledValue::new("Since reset", "none")];
    }
    errors
        .nonzero_counts()
        .map(|error| LabeledValue::new(error.kind, Quantity::count(error.count)))
        .chain([LabeledValue::new(
            "Reset with",
            errors.reset_command.clone(),
        )])
        .collect()
}

const DRIVE_HEALTH_GLYPH: Phosphor = Phosphor::Thermometer(Weight::Regular);

impl PhysicalDriveGroup {
    pub(super) fn drive_health_rows<'view>(
        disk: &'view KernelDevice,
        samples: &'view PhysicalDiskSamples,
    ) -> Vec<GroupIndicator<'view>> {
        samples
            .drive_health
            .indicator_rows(
                |held_snapshot| drive_health_indicator(held_snapshot).when_shown(),
                DRIVE_HEALTH_GLYPH.into(),
            )
            .into_iter()
            .map(|health_row| Self::wired_drive_health_indicator(disk, samples, health_row))
            .collect()
    }

    fn wired_drive_health_indicator<'view>(
        disk: &'view KernelDevice,
        samples: &'view PhysicalDiskSamples,
        health_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        health_indicator
            .with_hover_card(Box::new(move |_| {
                samples
                    .drive_health
                    .sections_described_by(drive_health_hover_card)
            }))
            .refreshed_by(DriveInteraction::Refresh(DriveSource::Health(
                disk.name.clone(),
            )))
    }
}
