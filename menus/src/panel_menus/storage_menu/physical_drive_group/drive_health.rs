use maud::html;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::AlertWatch},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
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
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::{DriveInteraction, DriveSource, PhysicalDiskSamples};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::storage_menu::physical_drive_group::DriveMessage,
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
    .with_state_toast(
        SeverityToast::new(Severity::Critical, "Drive needs attention").with_body(body),
    )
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

pub struct DriveHealthState<'model> {
    pub disk: &'model KernelDevice,
    pub samples: &'model PhysicalDiskSamples,
}

impl<'model> PanelNode<'model> for DriveHealthState<'model> {
    type Message = DriveMessage;
    type Interaction = DriveInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(DriveHealth::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(DRIVE_HEALTH_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.samples
            .drive_health
            .sections_described_by(drive_health_hover_card)
    }
}

impl<'model> Indicator<'model> for DriveHealthState<'model> {
    type Reading = DriveHealth;

    fn default_watch(&self) -> AlertWatch {
        AlertWatch::Watched
    }

    fn reading(&self) -> Held<'model, DriveHealth> {
        Held::from(&self.samples.drive_health)
    }

    fn readout(
        &self,
        health: &'model DriveHealth,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match health.temperature.current() {
                Some(temperature) => ReadoutLabel::Labeled(celsius_text(temperature)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        health: &'model DriveHealth,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        drive_health_alert(health)
    }

    fn refresh(&self, _config: &Config) -> Refresh<DriveMessage, DriveInteraction> {
        Refresh::Interaction(DriveInteraction::Refresh(DriveSource::Health(
            self.disk.name.clone(),
        )))
    }
}
