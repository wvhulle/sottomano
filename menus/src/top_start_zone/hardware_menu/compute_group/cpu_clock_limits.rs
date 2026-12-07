use std::cmp::Reverse;

use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::cpu_memory_compute::{
    cpu_clock_frequency::{ClockLimitKind, CpuClock},
    kernel_frequency_limit_causes::FrequencyLimitCause,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ComputeReadings, core_grid_sections::cpu_ranges};
use crate::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, NodeValue,
        PanelItem, PanelNode, PlacedReading,
    },
};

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

pub const CPU_CLOCK_LIMITS_NAME: &str = "CPU clock limits";

pub struct CpuClockLimits {
    pub state: IndicatorState,
}

impl CpuClockLimits {
    pub fn limits_alert(&self, cpu_clock: &CpuClock) -> NodeAlert<NodeStateMessage> {
        NodeAlert::from(match cpu_clock.limit_kind() {
            ClockLimitKind::Thermal => Severity::Critical,
            ClockLimitKind::NonThermal => Severity::Warning,
        })
    }
}

impl PanelNode for CpuClockLimits {
    type Message = NodeStateMessage;
    type Input<'input> = PlacedReading<'input, ComputeReadings>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, ComputeReadings>,
    ) -> Element<'node, NodeStateMessage> {
        fn value_view<'node>(
            config: &'node Config,
            readings: &'node ComputeReadings,
        ) -> Element<'node, NodeStateMessage> {
            NodeValue::from(&readings.cpu_clock).view(config, |cpu_clock| {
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
            })
        }

        fn icon_view<'node>(
            config: &Config,
            readings: &ComputeReadings,
        ) -> Element<'node, NodeStateMessage> {
            let look = match readings.cpu_clock.get() {
                Some(cpu_clock) if cpu_clock.limited_cores() > 0 => StatusLook {
                    severity: match cpu_clock.limit_kind() {
                        ClockLimitKind::Thermal => Severity::Critical,
                        ClockLimitKind::NonThermal => Severity::Warning,
                    },
                    ..StatusLook::default()
                },
                Some(_) | None => StatusLook::default(),
            };

            IconGlyph::from(Phosphor::Gauge(Weight::Regular))
                .view(config.theme.font.icon_size_px, look.glyph_color())
        }

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config, input.reading))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config, input.reading))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message)
    }
}

impl HoverCarded for CpuClockLimits {
    type CardInput<'input> = PlacedReading<'input, ComputeReadings>;

    fn name(&self) -> NodeName {
        NodeName::fixed(CPU_CLOCK_LIMITS_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let readings = input.reading;
        let sections = {
            readings.cpu_clock.sections_described_by(|cpu_clock| {
                let spreads = cause_spreads(cpu_clock);
                if spreads.is_empty() {
                    return Vec::new();
                }
                vec![Section::new(
                    "Published limits",
                    dictionary_table(spreads.iter().map(|spread| {
                        let spread_text = if spread.cpus.len() == cpu_clock.limit_causes.len() {
                            "all CPUs".to_owned()
                        } else {
                            format!("CPUs {}", cpu_ranges(spread.cpus.iter().copied()))
                        };
                        LabeledValue::new(cause_text(spread.cause), spread_text)
                            .level(cause_level(spread.cause))
                    })),
                )]
            })
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
