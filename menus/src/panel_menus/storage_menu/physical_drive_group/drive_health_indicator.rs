use maud::html;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{SeverityToast, ToastBody},
    shell_theme::indicator_state::{Activity, IndicatorState},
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
use sottomano_toml_config::severity::Severity;

use super::{DriveInteraction, DriveSource, PhysicalDiskSamples, PhysicalDriveGroup};
use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::IndicatorListing,
};

pub(crate) fn drive_health_indicator(health: &DriveHealth) -> GroupIndicator<'_> {
    let error_level = if health.errors.iter().any(|errors| errors.total() > 0) {
        Severity::Critical
    } else {
        Severity::Normal
    };
    let temperature_text = health.temperature.current().map(celsius_text);
    let (label, body) = match temperature_text {
        Some(text) => (
            ReadoutLabel::Labeled(text.clone()),
            ToastBody::from(html! { (text) }),
        ),
        None => (ReadoutLabel::Unlabeled, ToastBody::Bodiless),
    };
    GroupIndicator::glyph_only(
        DriveHealth::NAME,
        Phosphor::Thermometer(Weight::Regular).into(),
        IndicatorState {
            activity: Activity::On,
            severity: health.temperature_level().max(error_level),
        },
    )
    .with_readout(IndicatorReadout {
        label,
        gauge: ReadoutGauge::Ungauged,
        badge: ReadoutBadge::Unbadged,
    })
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "Drive needs attention").with_body(body),
    )
    .with_hover_card(Box::new(move |_| drive_health_hover_card(health)))
}

pub(crate) fn drive_health_hover_card(health: &DriveHealth) -> Vec<Section> {
    let thresholds = health
        .temperature
        .current()
        .map(|_| health.temperature_thresholds());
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
    let threshold_section = Section::new(
        "Thresholds",
        dictionary_table(thresholds.into_iter().flat_map(|thresholds| {
            [
                LabeledValue::new("Warns above", Quantity::temperature(thresholds.warning)),
                LabeledValue::new("Critical above", thresholds.critical_text()),
            ]
        })),
    );
    [summary, threshold_section, Section::from(health)]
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
    pub(super) fn drive_health_listing<'view>(
        disk: &'view KernelDevice,
        samples: &'view PhysicalDiskSamples,
    ) -> IndicatorListing<'view> {
        samples
            .drive_health
            .indicator_listing(
                |held_snapshot| drive_health_indicator(held_snapshot).when_shown(),
                DRIVE_HEALTH_GLYPH.into(),
            )
            .map_indicators(|health_row| {
                Self::wired_drive_health_indicator(disk, samples, health_row)
            })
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
