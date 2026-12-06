use std::cmp::Reverse;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::cpu_memory_compute::{
    cpu_clock_frequency::{ClockLimitKind, CpuClock},
    kernel_frequency_limit_causes::FrequencyLimitCause,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ComputeGroup, ComputeInteraction, ComputeMessage, core_grid_sections::cpu_ranges};
use crate::group_indicators::{
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
    panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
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

pub struct ClockLimitCauses<'view> {
    pub clock: &'view CpuClock,
}

impl ClockLimitCauses<'_> {
    fn spreads(&self) -> Vec<CauseSpread> {
        let mut spreads = self
            .clock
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

    fn spread_text(&self, spread: &CauseSpread) -> String {
        if spread.cpus.len() == self.clock.limit_causes.len() {
            "all CPUs".to_owned()
        } else {
            format!("CPUs {}", cpu_ranges(spread.cpus.iter().copied()))
        }
    }

    fn severity(&self) -> Severity {
        match self.clock.limit_kind() {
            ClockLimitKind::Thermal => Severity::Critical,
            ClockLimitKind::NonThermal => Severity::Warning,
        }
    }
}

impl ClockLimitCauses<'_> {
    fn sections(&self) -> Vec<Section> {
        vec![Section::new(
            "Published limits",
            dictionary_table(self.spreads().iter().map(|spread| {
                LabeledValue::new(cause_text(spread.cause), self.spread_text(spread))
                    .level(cause_level(spread.cause))
            })),
        )]
    }

    fn label(&self) -> ReadoutLabel {
        let spreads = self.spreads();
        match spreads.first() {
            Some(most_severe) => ReadoutLabel::Labeled(match spreads.len() - 1 {
                0 => cause_text(most_severe.cause),
                others => format!("{} +{others}", cause_text(most_severe.cause)),
            }),
            None => ReadoutLabel::Unlabeled,
        }
    }
}

pub struct CpuClockLimits<'model> {
    pub compute: &'model ComputeGroup,
}

impl<'model> PanelNode<'model> for CpuClockLimits<'model> {
    type Message = ComputeMessage;
    type Interaction = ComputeInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("CPU clock limits")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Gauge(Weight::Regular).into())
    }

    fn source(&self, _config: &Config) -> Subscription<ComputeMessage> {
        snapshot_subscription::<CpuClock>(()).map(ComputeMessage::CpuClock)
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.compute
            .cpu_clock
            .sections_described_by(|clock| ClockLimitCauses { clock }.sections())
    }
}

impl<'model> Indicator<'model> for CpuClockLimits<'model> {
    type Reading = CpuClock;

    fn reading(&self) -> Held<'model, CpuClock> {
        Held::from(&self.compute.cpu_clock)
    }

    fn listed(&self, clock: &'model CpuClock) -> Presence {
        if clock.limited_cores() > 0 {
            Presence::Listed
        } else {
            Presence::Unlisted
        }
    }

    fn readout(
        &self,
        cpu_clock: &'model CpuClock,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ClockLimitCauses { clock: cpu_clock }.label(),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        cpu_clock: &'model CpuClock,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            "CPU clock limits",
            ClockLimitCauses { clock: cpu_clock }.severity(),
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<ComputeMessage, ComputeInteraction> {
        Refresh::Fetch(first_delivery::<CpuClock>(()).map(ComputeMessage::CpuClock))
    }
}
