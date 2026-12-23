use std::sync::Arc;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, PanelItem,
    PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, shown_hover_card::HoverCard,
        },
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClockSpeed, GpuClocks, GpuClocksSource, GpuFanDuty, GpuPerformanceState,
        GpuThrottleReason,
    },
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::Frequency, frequency::megahertz},
};

use super::gpu_device_access::GpuDevice;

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
    pub clocks: LatestSourceValue<GpuClocksSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum GpuCoreClockMessage {
    Clocks(Result<Arc<GpuClocks>, <GpuClocksSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for GpuCoreClockMessage {
    fn from(message: NodeStateMessage) -> Self {
        GpuCoreClockMessage::State(message)
    }
}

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
                        panel_figures(&config.theme.font, megahertz_text(clock_label.current))
                            .into()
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
                self.clocks.receive_polled(delivery, clock);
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
        let sections = [
            device.snapshot_section(|gpu_snapshot| match gpu_snapshot.graphics_clock {
                GpuClockSpeed::Reported(current) => SectionBody::from(&GpuClockLabel { current }),
                GpuClockSpeed::NotExposed => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph(
                        "the driver reports no graphics clock".into(),
                    ),
                },
            }),
            self.clocks.section(gpu_clocks_section),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
