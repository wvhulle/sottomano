use std::{
    cmp::Reverse,
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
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
    shell_theme::{status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        cpu_clock_frequency::{ClockLimitKind, CpuClock, CpuClockSource},
        kernel_frequency_limit_causes::FrequencyLimitCause,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ComputeGroup, ComputeIndicatorMessage, ComputeInput, core_grid_sections::cpu_ranges};

pub(super) fn cause_text(cause: FrequencyLimitCause) -> String {
    match cause {
        FrequencyLimitCause::BoostDisabled => "boost off".to_owned(),
        FrequencyLimitCause::PolicyCap => "policy cap".to_owned(),
        FrequencyLimitCause::KernelThermalCooling { level, deepest } => {
            format!("kernel cooling {level}/{deepest}")
        }
    }
}

pub(super) fn cause_level(cause: FrequencyLimitCause) -> Severity {
    match cause {
        FrequencyLimitCause::KernelThermalCooling { .. } => Severity::Critical,
        FrequencyLimitCause::BoostDisabled | FrequencyLimitCause::PolicyCap => Severity::Warning,
    }
}

pub(super) fn causes_text(causes: &[FrequencyLimitCause]) -> Option<String> {
    (!causes.is_empty()).then(|| {
        causes
            .iter()
            .map(|cause| cause_text(*cause))
            .collect::<Vec<_>>()
            .join(", ")
    })
}

struct CauseSpread {
    cause: FrequencyLimitCause,
    cpus: Vec<u32>,
}

fn cause_spreads(clock: &CpuClock) -> Vec<CauseSpread> {
    let mut spreads = clock
        .limit_causes
        .iter()
        .flat_map(|core| core.causes.iter().map(|cause| (core.core, *cause)))
        .fold(Vec::<CauseSpread>::new(), |mut spreads, (cpu, cause)| {
            match spreads.iter_mut().find(|spread| spread.cause == cause) {
                Some(spread) => spread.cpus.push(cpu),
                None => spreads.push(CauseSpread {
                    cause,
                    cpus: vec![cpu],
                }),
            }
            spreads
        });
    spreads.sort_by_key(|spread| Reverse(cause_level(spread.cause)));
    spreads
}

pub struct CpuClockLimits {
    pub state: ChildState,
    pub sections: BTreeMap<CpuClockLimitsSection, SectionNode<CpuClockLimits>>,
}

fn limits_severity(cpu_clock: &CpuClock) -> Severity {
    match cpu_clock.limit_kind() {
        ClockLimitKind::Thermal => Severity::Critical,
        ClockLimitKind::NonThermal => Severity::Warning,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuClockLimitsSection {
    LimitCauses,
}

impl Default for CpuClockLimits {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                CpuClockLimitsSection::LimitCauses,
                SectionNode::<CpuClockLimits>::listed(CpuClockSource::NAME, limit_causes_section),
            )]),
        }
    }
}

impl Display for CpuClockLimits {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CPU clock limits")
    }
}

fn limit_causes_section(
    _node: &CpuClockLimits,
    input: ComputeInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input.readings.cpu_clock.section(|cpu_clock| {
        let spreads = cause_spreads(cpu_clock);
        if spreads.is_empty() {
            return SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("no clock limits published".into()),
            };
        }
        SectionBody::from(dictionary_table(spreads.iter().map(|spread| {
            let spread_text = if spread.cpus.len() == cpu_clock.limit_causes.len() {
                "all CPUs".to_owned()
            } else {
                format!("CPUs {}", cpu_ranges(spread.cpus.iter().copied()))
            };
            LabeledValue::new(cause_text(spread.cause), spread_text)
                .level(cause_level(spread.cause))
        })))
    })
}

impl Index<CpuClockLimitsSection> for CpuClockLimits {
    type Output = SectionNode<CpuClockLimits>;

    fn index(&self, section: CpuClockLimitsSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for CpuClockLimits {
    type ChildKey = CpuClockLimitsSection;
    type Child = SectionNode<CpuClockLimits>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ComputeInput<'parent>;
    type Message = ComputeIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = CpuClockLimitsSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ComputeGroup> for CpuClockLimits {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ComputeInput<'_>, _clock: Clock) -> Presence {
        match input.readings.cpu_clock.get() {
            Some(cpu_clock) if cpu_clock.limited_cores() > 0 => Presence::Listed,
            Some(_) | None => Presence::Unlisted,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Gauge(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ComputeIndicatorMessage> {
        let look = match input.readings.cpu_clock.get() {
            Some(cpu_clock) if cpu_clock.limited_cores() > 0 => StatusLook {
                severity: limits_severity(cpu_clock),
                ..StatusLook::default()
            },
            Some(_) | None => StatusLook::default(),
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: ComputeInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ComputeIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(&input.readings.cpu_clock).view(
            config,
            |cpu_clock| {
                let spreads = cause_spreads(cpu_clock);
                match spreads.first() {
                    Some(most_severe) => panel_text(
                        &config.theme.font,
                        match spreads.len() - 1 {
                            0 => cause_text(most_severe.cause),
                            others => format!("{} +{others}", cause_text(most_severe.cause)),
                        },
                    )
                    .into(),
                    None => Space::new().into(),
                }
            },
        ))
    }

    fn reading_changed(
        &mut self,
        input: ComputeInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ComputeIndicatorMessage>> {
        match input.readings.cpu_clock.get() {
            Some(cpu_clock) => {
                self.state
                    .indicator_mut()
                    .observed(limits_severity(cpu_clock), config, clock)
            }
            None => NodeAction::None,
        }
    }
}
