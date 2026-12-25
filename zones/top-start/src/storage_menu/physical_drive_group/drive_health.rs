use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use maud::html;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hardware_identity_sections::HardwareIdentity,
        hover_card_body::{
            Caption, Section, SectionBody, SectionContent, dictionary_table,
            shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::{SeverityToast, ToastBody},
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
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
    temperature_rule(NodeAlert::from(health.temperature_level().max(error_level)))
        .critical_past(Crossing::Above, &TOLERATED_IO_ERRORS, |errors| {
            format!("{errors} I/O errors")
        })
        .with_state_toast(
            SeverityToast::new(Severity::Critical, "Drive needs attention").with_body(body),
        )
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

const DRIVE_HEALTH_GLYPH: Phosphor = Phosphor::Thermometer(Weight::Regular);

pub struct DriveHealthState {
    pub health: LatestSourceValue<DriveHealthSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum DriveHealthMessage {
    Health(Result<DriveHealth, <DriveHealthSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DriveHealthMessage {
    fn from(message: NodeStateMessage) -> Self {
        DriveHealthMessage::State(message)
    }
}

impl DriveHealthState {
    fn icon_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, DriveHealthMessage> {
        let look = match self.health.get() {
            Some(health) => StatusLook {
                severity: health.temperature_level(),
                ..StatusLook::default()
            },
            None => StatusLook::default(),
        };
        let look = self.state.recovery.shown_look(look, clock);

        IconGlyph::from(DRIVE_HEALTH_GLYPH).view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value_view<'node>(&'node self, config: &'node Config) -> Element<'node, DriveHealthMessage> {
        NodeValue::from(&self.health).view(config, |health| match health.temperature.current() {
            Some(temperature) => {
                panel_figures(&config.theme.font, celsius_text(temperature)).into()
            }
            None => Space::new().into(),
        })
    }
}

impl PanelNode for DriveHealthState {
    type Message = DriveHealthMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DriveHealthMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: DriveHealthMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DriveHealthMessage> {
        match message {
            DriveHealthMessage::Health(delivery) => {
                self.health.receive(delivery, clock);
                let Some(health) = self.health.get() else {
                    return NodeAction::None;
                };
                self.state.raised(
                    &drive_health_alert(health),
                    &self.name(),
                    config,
                    clock,
                    parent_state,
                )
            }
            DriveHealthMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for DriveHealthState {
    fn name(&self) -> NodeName {
        NodeName::fixed(DriveHealthSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections: Vec<Section> = [
            self.health.section(drive_health_section),
            self.health.titled_section("I/O errors", |health_value| {
                io_errors_section(&DriveIoErrors::from(health_value))
            }),
        ]
        .into_iter()
        .chain(
            self.health
                .get()
                .into_iter()
                .flat_map(HardwareIdentity::from)
                .map(|identity_body| self.health.titled_section("Hardware", |_| identity_body)),
        )
        .collect();
        self.gestures(config, from_parent).hover_card(sections)
    }
}
