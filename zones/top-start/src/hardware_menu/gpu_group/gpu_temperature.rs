use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use maud::html;
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, Presence, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    notification_toasts::ongoing_toast::SeverityToast,
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        pci_gpu_samples::{
            GpuSnapshotSource, GpuTemperatureLimits, GpuTemperatureReading, GpuTemperatureThreshold,
        },
        temperature_thresholds::celsius_text,
    },
};
use sottomano_toml_config::{
    Config,
    severity::{Crossing, Severity},
};
use uom::si::f64::ThermodynamicTemperature;

use super::gpu_card::{GpuCard, GpuIndicatorMessage, GpuInput};

#[derive(Clone, Copy)]
pub struct GpuTemperatureLabel {
    pub current: ThermodynamicTemperature,
    pub limits: GpuTemperatureLimits,
}

impl GpuTemperatureLabel {
    #[must_use]
    pub fn alert<Message>(self) -> NodeAlert<Message> {
        let label = celsius_text(self.current);
        let celsius = |limit: &ThermodynamicTemperature| celsius_text(*limit);
        let alert = NodeAlert::new(
            self.status_look(),
            SeverityToast::new(Severity::Critical, "GPU overheating").with_body(html! { (label) }),
        );
        let alert = match self.limits.target_max {
            GpuTemperatureThreshold::Reported(target) => {
                alert.warning_past(Crossing::AtOrAbove, &target, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        };
        match self.limits.slowdown {
            GpuTemperatureThreshold::Reported(slowdown) => {
                alert.critical_past(Crossing::AtOrAbove, &slowdown, celsius)
            }
            GpuTemperatureThreshold::NotExposed => alert,
        }
    }

    fn status_look(&self) -> StatusLook {
        let reached = |threshold: GpuTemperatureThreshold| matches!(threshold, GpuTemperatureThreshold::Reported(limit) if Crossing::AtOrAbove.past(&self.current, &limit));
        if reached(self.limits.slowdown) {
            StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            }
        } else if reached(self.limits.target_max) {
            StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            }
        } else {
            StatusLook::default()
        }
    }
}

impl From<&GpuTemperatureLabel> for SectionBody {
    fn from(gpu_temperature_label: &GpuTemperatureLabel) -> Self {
        SectionBody::from(dictionary_table([LabeledValue::new(
            "GPU",
            Quantity::temperature(gpu_temperature_label.current),
        )]))
    }
}

pub struct GpuTemperature {
    pub state: ChildState,
    pub sections: BTreeMap<GpuTemperatureSection, SectionNode<GpuTemperature>>,
}

fn temperature_section(
    _node: &GpuTemperature,
    input: GpuInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input
        .device
        .snapshot_section(|gpu_snapshot| match gpu_snapshot.temperature {
            GpuTemperatureReading::Measured(current) => SectionBody::from(&GpuTemperatureLabel {
                current,
                limits: input.device.model.temperature_limits,
            }),
            GpuTemperatureReading::NoSensor => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("the GPU has no temperature sensor".into()),
            },
        })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuTemperatureSection {
    Temperature,
}

impl Default for GpuTemperature {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                GpuTemperatureSection::Temperature,
                SectionNode::<GpuTemperature>::listed(GpuSnapshotSource::NAME, temperature_section),
            )]),
        }
    }
}

impl Display for GpuTemperature {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("GPU temperature")
    }
}

impl Index<GpuTemperatureSection> for GpuTemperature {
    type Output = SectionNode<GpuTemperature>;

    fn index(&self, section: GpuTemperatureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GpuTemperature {
    type ChildKey = GpuTemperatureSection;
    type Child = SectionNode<GpuTemperature>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = GpuInput<'parent>;
    type Message = GpuIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = GpuTemperatureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<GpuCard> for GpuTemperature {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: GpuInput<'_>, _clock: Clock) -> Presence {
        match input.device.temperature_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::ThermometerSimple(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: GpuInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, GpuIndicatorMessage> {
        let look = match input.device.temperature_label() {
            Some(label) => label.status_look(),
            None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: GpuInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, GpuIndicatorMessage> {
        ControlledValue::Uncontrolled(input.device.snapshot_value().unlisted_while_missing().view(
            config,
            |_snapshot| match input.device.temperature_label() {
                Some(label) => {
                    panel_figures(&config.theme.font, celsius_text(label.current)).into()
                }
                None => Space::new().into(),
            },
        ))
    }

    fn reading_changed(
        &mut self,
        input: GpuInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<GpuIndicatorMessage>> {
        match input.device.temperature_label() {
            Some(label) => self.state.raised(
                label.alert(),
                self.to_string(),
                config,
                clock,
                input.group_state,
            ),
            None => NodeAction::None,
        }
    }
}
