use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, Subscription, widget::Space};
use maud::html;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, NodeValue, Presence,
        SectionNode, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{SeverityToast, ToastBody},
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::temperature_thresholds::celsius_text,
    disk_storage::{
        drive_temperature_health::{
            DriveHealth, DriveHealthSource, DriveIoErrors, DriveTemperature, MissingSensor,
        },
        filesystem_device_errors::DeviceErrors,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity, SeverityLimits},
};

use super::disk_drive_card::{DiskDriveCard, DriveIndicatorMessage, DriveInput};

const TOLERATED_IO_ERRORS: u64 = 0;

fn drive_health_alert<Message>(health: &DriveHealth) -> NodeAlert<Message> {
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
    let temperature_rule = |alert: NodeAlert<Message>| match health.temperature {
        DriveTemperature::Reported { .. } => alert
            .limited_by(
                Crossing::Above,
                &SeverityLimits::from(thresholds),
                |limit| celsius_text(*limit),
            )
            .noting_critical(&format!("({})", thresholds.basis.text(thresholds.critical))),
        DriveTemperature::Unreported(_) => alert,
    };
    temperature_rule(NodeAlert::new(
        health.temperature_level().max(error_level),
        SeverityToast::new(Severity::Critical, "Drive needs attention").with_body(body),
    ))
    .critical_past(Crossing::Above, &TOLERATED_IO_ERRORS, |errors| {
        format!("{errors} I/O errors")
    })
}

fn drive_health_section(health: &DriveHealth) -> SectionBody {
    let temperature_cell = match health.temperature {
        DriveTemperature::Reported { current, .. } => Quantity::temperature(current).into(),
        DriveTemperature::Unreported(MissingSensor::DrivetempNotLoaded) => {
            ValueCell::from("load the drivetemp kernel module")
        }
        DriveTemperature::Unreported(MissingSensor::NotExposed) => {
            ValueCell::from("not reported by the drive")
        }
    };
    SectionBody::from(dictionary_table([
        LabeledValue::new("Drive", health.device_name.as_str()),
        LabeledValue::new("Temperature", temperature_cell),
    ]))
}

fn io_errors_section(io_errors: &DriveIoErrors) -> SectionBody {
    if io_errors.errors.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no error counters for this drive".into()),
        };
    }
    SectionBody::from(dictionary_table(
        io_errors.errors.iter().flat_map(error_entries),
    ))
}

fn error_entries(errors: &DeviceErrors) -> Vec<LabeledValue> {
    if errors.total() == 0 {
        return vec![LabeledValue::new(
            errors.counted_on.clone(),
            "none since reset",
        )];
    }
    errors
        .nonzero_counts()
        .map(|error| {
            LabeledValue::new(
                format!("{} on {}", error.kind, errors.counted_on),
                Quantity::count(error.count),
            )
        })
        .chain([LabeledValue::new(
            "Reset with",
            errors.reset_command.clone(),
        )])
        .collect()
}

pub struct DriveHealthState {
    pub state: ChildState,
    pub health: LatestSourceValue<DriveHealthSource>,
    pub sections: BTreeMap<DriveHealthSection, SectionNode<DriveHealthState>>,
}

fn hardware_presence(node: &DriveHealthState, _input: DriveInput<'_>) -> Presence {
    match node.health.get().map(HardwareIdentity::from) {
        Some(identity) if !identity.identity_rows.is_empty() => Presence::Listed,
        Some(_) | None => Presence::Unlisted,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DriveHealthSection {
    Health,
    IoErrors,
    Hardware,
}

impl Default for DriveHealthState {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            health: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    DriveHealthSection::Health,
                    SectionNode::<DriveHealthState>::listed(
                        DriveHealthSource::NAME,
                        |node, _input, _config, _clock| node.health.section(drive_health_section),
                    ),
                ),
                (
                    DriveHealthSection::IoErrors,
                    SectionNode::<DriveHealthState>::listed(
                        "I/O errors",
                        |node, _input, _config, _clock| {
                            node.health
                                .section(|health| io_errors_section(&DriveIoErrors::from(health)))
                        },
                    ),
                ),
                (
                    DriveHealthSection::Hardware,
                    SectionNode::<DriveHealthState> {
                        title: "Hardware",
                        presence: hardware_presence,
                        draw: |node, _input, _config, _clock| {
                            node.health.section(|health| {
                                SectionBody::from(dictionary_table(
                                    HardwareIdentity::from(health).identity_rows,
                                ))
                            })
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for DriveHealthState {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(DriveHealthSource::NAME)
    }
}

impl Index<DriveHealthSection> for DriveHealthState {
    type Output = SectionNode<DriveHealthState>;

    fn index(&self, section: DriveHealthSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DriveHealthState {
    type ChildKey = DriveHealthSection;
    type Child = SectionNode<DriveHealthState>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = DriveInput<'parent>;
    type Message = DriveIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DriveHealthSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DiskDriveCard> for DriveHealthState {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Thermometer(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        _input: DriveInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, DriveIndicatorMessage> {
        let look = match self.health.get() {
            Some(health) => StatusLook {
                severity: health.temperature_level(),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        _input: DriveInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, DriveIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&self.health).view(config, |health| {
            match health.temperature.current() {
                Some(temperature) => {
                    panel_figures(&config.theme.font, celsius_text(temperature)).into()
                }
                None => Space::new().into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: DriveIndicatorMessage,
        input: DriveInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<DriveIndicatorMessage>> {
        let DriveIndicatorMessage::Health(delivery) = message;
        self.health.receive(delivery, clock);
        let Some(health) = self.health.get() else {
            return NodeAction::None;
        };
        self.state.raised(
            drive_health_alert(health),
            self.to_string(),
            config,
            clock,
            input.group_state,
        )
    }

    fn subscription(
        &self,
        input: DriveInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<DriveIndicatorMessage> {
        match liveness {
            Liveness::Open | Liveness::Shown => source_subscription(DriveHealthSource {
                disk: input.disk.clone(),
                sensor: config.panel_menus.storage.drive.temperature_sensors.clone(),
            })
            .map(DriveIndicatorMessage::Health),
            Liveness::Closed => Subscription::none(),
        }
    }
}
