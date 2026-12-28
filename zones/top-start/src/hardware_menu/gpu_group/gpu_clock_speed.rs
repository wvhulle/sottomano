use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClockSpeed, GpuClocks, GpuClocksSource, GpuFanDuty, GpuPerformanceState,
        GpuSnapshotSource, GpuThrottleReason,
    },
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Frequency, frequency::megahertz},
};

use super::gpu_card::{GpuCard, GpuIndicatorMessage, GpuInput};

fn megahertz_text(frequency: Frequency) -> String {
    format!("{:.0}", frequency.into_format_args(megahertz, Abbreviation))
}

#[derive(Clone, Copy)]
pub struct GpuClockLabel {
    pub current: Frequency,
}

impl From<&GpuClockLabel> for SectionBody {
    fn from(gpu_clock_label: &GpuClockLabel) -> Self {
        SectionBody::from(dictionary_table([LabeledValue::new(
            "Graphics clock",
            Quantity::clock_megahertz(gpu_clock_label.current),
        )]))
    }
}

pub fn gpu_clocks_section(gpu_clocks: &GpuClocks) -> SectionBody {
    let reported = |key, speed: GpuClockSpeed| match speed {
        GpuClockSpeed::Reported(frequency) => {
            Some(LabeledValue::new(key, Quantity::clock_megahertz(frequency)))
        }
        GpuClockSpeed::NotExposed => None,
    };
    let performance_state = match gpu_clocks.performance_state {
        GpuPerformanceState::PowerState(state) => {
            Some(LabeledValue::new("Performance state", format!("P{state}")))
        }
        GpuPerformanceState::NotExposed => None,
    };
    let fan = match gpu_clocks.fan {
        GpuFanDuty::Spinning(speed) => Some(LabeledValue::new("Fan", Quantity::share(speed))),
        GpuFanDuty::NotExposed => None,
    };
    let throttled_by = gpu_clocks
        .throttle_reasons
        .iter()
        .map(|reason| LabeledValue::new("Throttled by", throttle_reason_text(*reason)));
    SectionBody::from(dictionary_table(
        [
            reported("Ceiling", gpu_clocks.graphics_clock_ceiling),
            reported("Memory clock", gpu_clocks.memory_clock),
            performance_state,
            fan,
        ]
        .into_iter()
        .flatten()
        .chain(throttled_by),
    ))
}

fn throttle_reason_text(reason: GpuThrottleReason) -> &'static str {
    match reason {
        GpuThrottleReason::SustainedPowerLimit => "Sustained power limit (PL1)",
        GpuThrottleReason::BurstPowerLimit => "Burst power limit (PL2)",
        GpuThrottleReason::PeakPowerLimit => "Peak current limit (PL4)",
        GpuThrottleReason::ProcessorHot => "Processor hot (PROCHOT)",
        GpuThrottleReason::RunningAverageThermalLimit => "Running average thermal limit",
        GpuThrottleReason::Thermal => "Thermal limit",
        GpuThrottleReason::VoltageRegulatorCurrent => "Voltage regulator current",
        GpuThrottleReason::VoltageRegulatorThermal => "Voltage regulator thermal alert",
    }
}

pub struct GpuCoreClock {
    pub state: ChildState,
    pub clocks: LatestSourceValue<GpuClocksSource>,
    pub sections: BTreeMap<GpuCoreClockSection, SectionNode<GpuCoreClock>>,
}

fn graphics_clock_section(
    _node: &GpuCoreClock,
    input: GpuInput<'_>,
    _config: &Config,
    _clock: Clock,
) -> Section {
    input
        .device
        .snapshot_section(|gpu_snapshot| match gpu_snapshot.graphics_clock {
            GpuClockSpeed::Reported(current) => SectionBody::from(&GpuClockLabel { current }),
            GpuClockSpeed::NotExposed => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("the driver reports no graphics clock".into()),
            },
        })
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuCoreClockSection {
    GraphicsClock,
    ClockLimits,
}

impl Default for GpuCoreClock {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            clocks: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    GpuCoreClockSection::GraphicsClock,
                    SectionNode::<GpuCoreClock>::listed(
                        GpuSnapshotSource::NAME,
                        graphics_clock_section,
                    ),
                ),
                (
                    GpuCoreClockSection::ClockLimits,
                    SectionNode::<GpuCoreClock>::listed(
                        GpuClocksSource::NAME,
                        |node, _input, _config, _clock| node.clocks.section(gpu_clocks_section),
                    ),
                ),
            ]),
        }
    }
}

impl Display for GpuCoreClock {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("GPU clock")
    }
}

impl Index<GpuCoreClockSection> for GpuCoreClock {
    type Output = SectionNode<GpuCoreClock>;

    fn index(&self, section: GpuCoreClockSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GpuCoreClock {
    type ChildKey = GpuCoreClockSection;
    type Child = SectionNode<GpuCoreClock>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = GpuInput<'parent>;
    type Message = GpuIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = GpuCoreClockSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<GpuCard> for GpuCoreClock {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: GpuInput<'_>, _clock: Clock) -> Presence {
        match input.device.clock_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        _input: GpuInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, GpuIndicatorMessage> {
        IconGlyph::from(Phosphor::WaveSine(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: GpuInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, GpuIndicatorMessage> {
        ControlledValue::Uncontrolled(input.device.snapshot_value().unlisted_while_missing().view(
            config,
            |_snapshot| match input.device.clock_label() {
                Some(label) => {
                    panel_figures(&config.theme.font, megahertz_text(label.current)).into()
                }
                None => Space::new().into(),
            },
        ))
    }

    fn update(
        &mut self,
        message: GpuIndicatorMessage,
        _input: GpuInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<GpuIndicatorMessage>> {
        if let GpuIndicatorMessage::Clocks(delivery) = message {
            self.clocks.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: GpuInput<'_>,
        liveness: Liveness,
        _config: &Config,
    ) -> Subscription<GpuIndicatorMessage> {
        let Some(gpu_handle) = input.device.awake_handle() else {
            return Subscription::none();
        };
        match liveness {
            Liveness::Open => source_subscription(GpuClocksSource {
                gpu_handle: gpu_handle.clone(),
            })
            .map(GpuIndicatorMessage::Clocks),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
