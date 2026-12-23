use std::sync::Arc;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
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
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuMemory, GpuProcessMemory, GpuProcessName, GpuProcesses, GpuProcessesSource,
        SharedGpuMemory, SystemMemoryReading,
    },
};
use sottomano_toml_config::Config;

use super::gpu_device_access::GpuDevice;

pub const GPU_MEMORY_NAME: &str = "GPU memory";

pub fn gpu_memory_section(gpu_memory: &GpuMemory) -> SectionBody {
    match gpu_memory {
        GpuMemory::Dedicated(vram) => SectionBody::from(dictionary_table([
            LabeledValue::new("VRAM", Quantity::share(vram.fill())),
            LabeledValue::new("Used", Quantity::size(vram.used)),
            LabeledValue::new("Total", Quantity::size(vram.total)),
        ])),
        GpuMemory::SharedWithSystem(shared) => shared_memory_section(shared),
    }
}

fn shared_memory_section(shared: &SharedGpuMemory) -> SectionBody {
    let system_row = match &shared.system {
        SystemMemoryReading::Read(system) => Some(LabeledValue::new(
            "System memory used",
            format!(
                "{} of {}",
                system.used.display().iec(),
                system.total.display().iec()
            ),
        )),
        SystemMemoryReading::Unreadable => None,
    };
    SectionBody::from(dictionary_table(
        [
            LabeledValue::new("Buffers allocated", Quantity::size(shared.allocated)),
            LabeledValue::new("Buffers resident", Quantity::size(shared.resident)),
        ]
        .into_iter()
        .chain(system_row),
    ))
}

pub fn gpu_processes_section(gpu_processes: &GpuProcesses) -> SectionBody {
    let resident_rows: Vec<LabeledValue> = gpu_processes
        .processes
        .iter()
        .filter_map(|process| {
            let GpuProcessMemory::Resident(resident) = process.resident_memory else {
                return None;
            };
            let process_label = match &process.name {
                GpuProcessName::Command(command) => command.clone(),
                GpuProcessName::Unreadable => process.pid.to_string(),
            };
            Some(LabeledValue::new(process_label, Quantity::size(resident)))
        })
        .collect();
    if resident_rows.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no processes use GPU memory".into()),
        };
    }
    SectionBody::from(dictionary_table(resident_rows))
}

pub struct GpuMemoryUse {
    pub processes: LatestSourceValue<GpuProcessesSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum GpuMemoryUseMessage {
    Processes(Result<Arc<GpuProcesses>, <GpuProcessesSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for GpuMemoryUseMessage {
    fn from(message: NodeStateMessage) -> Self {
        GpuMemoryUseMessage::State(message)
    }
}

impl GpuMemoryUse {
    fn title(device: &GpuDevice) -> &'static str {
        match device.memory() {
            Some(GpuMemory::SharedWithSystem { .. }) => GPU_MEMORY_NAME,
            Some(GpuMemory::Dedicated(_)) | None => "VRAM",
        }
    }
}

impl PanelNode for GpuMemoryUse {
    type Message = GpuMemoryUseMessage;
    type FromParent<'parent> = &'parent GpuDevice;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, GpuMemoryUseMessage> {
        fn value_view<'node>(
            config: &'node Config,
            device: &'node GpuDevice,
        ) -> Element<'node, GpuMemoryUseMessage> {
            device.snapshot_value().unlisted_while_missing().view(
                config,
                |snapshot| match &snapshot.memory {
                    GpuMemory::Dedicated(vram) => Gauge::new(
                        vram.fill(),
                        StatusLook::default(),
                        config.theme.font.icon_size_px,
                        config.theme.line_widths.fill_gauges,
                    )
                    .into(),
                    GpuMemory::SharedWithSystem(shared) => panel_figures(
                        &config.theme.font,
                        shared.allocated.display().iec_short().to_string(),
                    )
                    .into(),
                },
            )
        }

        fn icon_view<'node>(config: &Config) -> Element<'node, GpuMemoryUseMessage> {
            IconGlyph::from(Phosphor::Memory(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(GpuMemoryUse::title(from_parent))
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
        message: GpuMemoryUseMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<GpuMemoryUseMessage> {
        match message {
            GpuMemoryUseMessage::Processes(delivery) => {
                self.processes.receive_polled(delivery, clock);
                NodeAction::None
            }
            GpuMemoryUseMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for GpuMemoryUse {
    fn name(&self) -> NodeName {
        NodeName::fixed(GPU_MEMORY_NAME)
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
            device.snapshot_section(|gpu_snapshot| gpu_memory_section(&gpu_snapshot.memory)),
            self.processes.section(gpu_processes_section),
        ];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
