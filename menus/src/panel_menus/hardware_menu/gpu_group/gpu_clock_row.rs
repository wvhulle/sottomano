use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClockSpeed, GpuClocks, GpuFanDuty, GpuPerformanceState, GpuThrottleReason, PciBusId,
    },
};
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Frequency, frequency::megahertz},
};

use super::{
    GpuDeviceNode, GpuGroup, GpuInteraction, GpuMessage,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

fn megahertz_text(frequency: Frequency) -> String {
    format!("{:.0}", frequency.into_format_args(megahertz, Abbreviation))
}

#[derive(Clone, Copy)]
pub struct GpuClockLabel {
    pub current: Frequency,
}

impl GpuClockLabel {
    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only("GPU clock", Phosphor::WaveSine(Weight::Regular).into())
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled(megahertz_text(self.current)),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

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

impl GpuGroup {
    pub(super) fn gpu_clock_rows<'view>(
        &'view self,
        bus: &'view PciBusId,
        device: &'view GpuDevice,
    ) -> Vec<GroupIndicator<'view>> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
            return Vec::new();
        };
        device
            .clock_label()
            .map(|clock_label| {
                clock_label
                    .indicator()
                    .with_hover_card(Box::new(move |_| {
                        let mut sections = snapshot.hover_card_with(clock_label.hover_card());
                        sections.extend(
                            self.clocks
                                .get(bus)
                                .unwrap_or(&SubscribedSnapshot::default())
                                .sections_described_by(gpu_clocks_sections),
                        );
                        sections
                    }))
                    .refreshed_by(GpuInteraction::Refresh(bus.clone()))
            })
            .into_iter()
            .collect()
    }
}

pub struct GpuClockRow<'model> {
    pub group: GpuDeviceNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for GpuClockRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = self.group;
        vec![Box::new(SourceNode {
            key: NodeKey::Source {
                owner: Box::new(self.key()),
                source: GpuClocks::NAME,
            },
            liveness: Liveness::Closed,
            subscribe: move || {
                group
                    .device
                    .readable_handle()
                    .cloned()
                    .map_or_else(Subscription::none, |handle| {
                        snapshot_subscription::<GpuClocks>(handle)
                            .with(group.bus.clone())
                            .map(|(bus, delivery)| GpuMessage::ClocksFetched(bus, delivery))
                            .map(PanelMenusMessage::from)
                    })
            },
        }) as BoxedNode<'model>]
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
