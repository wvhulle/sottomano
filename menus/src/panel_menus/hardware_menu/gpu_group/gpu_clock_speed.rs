use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClockSpeed, GpuClocks, GpuFanDuty, GpuPerformanceState, GpuThrottleReason, PciBusId,
    },
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Frequency, frequency::megahertz},
};

use super::{
    GpuGroup, GpuInteraction, GpuMessage,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Presence, Refresh, SharedSource},
    },
    panel_menus::{hardware_menu::gpu_group::GpuSnapshot, menu_routing::PanelMenusMessage},
};

fn megahertz_text(frequency: Frequency) -> String {
    format!("{:.0}", frequency.into_format_args(megahertz, Abbreviation))
}

#[derive(Clone, Copy)]
pub struct GpuClockLabel {
    pub current: Frequency,
}

impl GpuClockLabel {
    pub fn hover_card(self) -> Vec<Section> {
        vec![Section::new(
            "Now",
            dictionary_table([LabeledValue::new(
                "Graphics clock",
                Quantity::clock_megahertz(self.current),
            )]),
        )]
    }
}

pub fn gpu_clocks_sections(gpu_clocks: &GpuClocks) -> Vec<Section> {
    let throttle_reasons = (!gpu_clocks.throttle_reasons.is_empty()).then(|| {
        Section::new(
            "Throttled by",
            dictionary_table(
                gpu_clocks
                    .throttle_reasons
                    .iter()
                    .map(|reason| LabeledValue::new(throttle_reason_text(*reason), "active")),
            ),
        )
    });
    let mut performance_rows = Vec::new();
    if let GpuClockSpeed::Reported(ceiling) = gpu_clocks.graphics_clock_ceiling {
        performance_rows.push(LabeledValue::new(
            "Ceiling",
            Quantity::clock_megahertz(ceiling),
        ));
    }
    if let GpuClockSpeed::Reported(memory) = gpu_clocks.memory_clock {
        performance_rows.push(LabeledValue::new(
            "Memory clock",
            Quantity::clock_megahertz(memory),
        ));
    }
    if let GpuPerformanceState::PowerState(state) = gpu_clocks.performance_state {
        performance_rows.push(LabeledValue::new("Performance state", format!("P{state}")));
    }
    if let GpuFanDuty::Spinning(speed) = gpu_clocks.fan {
        performance_rows.push(LabeledValue::new("Fan", Quantity::share(speed)));
    }
    [Section::new(
        "Performance",
        dictionary_table(performance_rows),
    )]
    .into_iter()
    .chain(throttle_reasons)
    .collect()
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

pub struct GpuCoreClock<'model> {
    pub gpu: &'model GpuGroup,
    pub bus: &'model PciBusId,
    pub device: &'model GpuDevice,
}

impl<'model> PanelNode<'model> for GpuCoreClock<'model> {
    type Message = GpuMessage;
    type Interaction = GpuInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed("GPU clock")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::WaveSine(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &self.device.access else {
            return Vec::new();
        };
        let device = self.device;
        let bus = self.bus;
        let clock_sections = device
            .clock_label()
            .map(|clock_label| snapshot.hover_card_with(clock_label.hover_card()))
            .unwrap_or_default();
        clock_sections
            .into_iter()
            .chain(
                self.gpu
                    .clocks
                    .get(bus)
                    .map(|clocks| clocks.sections_described_by(gpu_clocks_sections))
                    .unwrap_or_default(),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(GpuClocks::NAME, move || {
                device
                    .readable_handle()
                    .cloned()
                    .map_or_else(Subscription::none, |handle| {
                        snapshot_subscription::<GpuClocks>(handle)
                            .with(bus.clone())
                            .map(|(bus, delivery)| GpuMessage::ClocksFetched(bus, delivery))
                            .map(PanelMenusMessage::from)
                    })
            })])
            .collect()
    }
}

impl<'model> Indicator<'model> for GpuCoreClock<'model> {
    type Reading = GpuSnapshot;

    fn reading(&self) -> Held<'model, GpuSnapshot> {
        self.device.held_snapshot().unlisted_while_absent()
    }

    fn listed(&self, _snapshot: &'model GpuSnapshot) -> Presence {
        match self.device.clock_label() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        _snapshot: &'model GpuSnapshot,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.device.clock_label() {
                Some(clock_label) => ReadoutLabel::Labeled(megahertz_text(clock_label.current)),
                None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<GpuMessage, GpuInteraction> {
        Refresh::Interaction(GpuInteraction::Refresh(self.bus.clone()))
    }
}
