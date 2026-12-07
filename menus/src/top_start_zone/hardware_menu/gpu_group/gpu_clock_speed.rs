use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotFetch,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClockSpeed, GpuClocks, GpuFanDuty, GpuPerformanceState, GpuThrottleReason,
    },
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Frequency, frequency::megahertz},
};

use super::gpu_device_access::{GpuDevice, GpuDeviceAccess};
use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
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
    let mut sections = Vec::new();
    if !performance_rows.is_empty() {
        sections.push(Section::new(
            "Performance",
            dictionary_table(performance_rows),
        ));
    }
    sections.extend(throttle_reasons);
    sections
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
    pub clocks: SubscribedSnapshot<GpuClocks>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum GpuCoreClockMessage {
    Clocks(SnapshotFetch<GpuClocks>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for GpuCoreClockMessage {
    fn from(message: NodeStateMessage) -> Self {
        GpuCoreClockMessage::State(message)
    }
}

impl GpuCoreClock {}

impl PanelNode for GpuCoreClock {
    type Message = GpuCoreClockMessage;
    type FromParent<'parent> = &'parent GpuDevice;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GpuCoreClockMessage> {
        fn value_view<'node>(
            config: &'node Config,
            device: &'node GpuDevice,
        ) -> Element<'node, GpuCoreClockMessage> {
            device
                .snapshot_value()
                .unlisted_while_missing()
                .view(config, |_snapshot| match device.clock_label() {
                    Some(clock_label) => {
                        panel_text(&config.theme.font, megahertz_text(clock_label.current)).into()
                    }
                    None => Space::new().into(),
                })
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, GpuCoreClockMessage> {
            IconGlyph::from(Phosphor::WaveSine(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, from_parent))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: GpuCoreClockMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<GpuCoreClockMessage> {
        match message {
            GpuCoreClockMessage::Clocks(delivery) => {
                self.clocks.receive(delivery, clock);
                NodeAction::None
            }
            GpuCoreClockMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for GpuCoreClock {
    fn name(&self) -> NodeName {
        NodeName::fixed("GPU clock")
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let device = from_parent;
        let sections = 'sections: {
            let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
                break 'sections Vec::new();
            };
            let clock_sections = match device.clock_label() {
                Some(clock_label) => snapshot.hover_card_with(clock_label.hover_card()),
                None => Vec::new(),
            };
            clock_sections
                .into_iter()
                .chain(self.clocks.sections_described_by(gpu_clocks_sections))
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
