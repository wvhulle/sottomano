use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::Element;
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
    localized_text::localized_quantities::Quantity,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotFetch,
    cpu_memory_compute::pci_gpu_samples::{
        GpuMemory, GpuProcessMemory, GpuProcessName, GpuProcesses, SharedGpuMemory,
        SystemMemoryReading,
    },
};
use sottomano_toml_config::Config;

use super::gpu_device_access::{GpuDevice, GpuDeviceAccess};
use crate::group_indicators::{
    gauge::Gauge,
    node_tree::{
        HoverCarded, IndicatorState, NodeAction, NodeCard, NodePlace, NodeStateMessage, PanelItem,
        PanelNode, PlacedReading,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub const GPU_MEMORY_NAME: &str = "GPU memory";

pub fn gpu_memory_sections(gpu_memory: &GpuMemory) -> Vec<Section> {
    match gpu_memory {
        GpuMemory::Dedicated(vram) => vec![Section::new(
            "Usage",
            dictionary_table([
                LabeledValue::new("VRAM", Quantity::share(vram.fill())),
                LabeledValue::new("Used", Quantity::size(vram.used)),
                LabeledValue::new("Total", Quantity::size(vram.total)),
            ]),
        )],
        GpuMemory::SharedWithSystem(shared) => shared_memory_sections(shared),
    }
}

fn shared_memory_sections(shared: &SharedGpuMemory) -> Vec<Section> {
    let buffers = Section::new(
        "GPU buffers",
        dictionary_table([
            LabeledValue::new("Allocated", Quantity::size(shared.allocated)),
            LabeledValue::new("Resident", Quantity::size(shared.resident)),
        ]),
    );
    match &shared.system {
        SystemMemoryReading::Read(system) => vec![
            buffers,
            Section::new(
                "System memory",
                dictionary_table([LabeledValue::new(
                    "Used",
                    format!(
                        "{} of {}",
                        system.used.display().iec(),
                        system.total.display().iec()
                    ),
                )]),
            ),
        ],
        SystemMemoryReading::Unreadable => vec![buffers],
    }
}

pub fn gpu_processes_sections(gpu_processes: &GpuProcesses) -> Vec<Section> {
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
        return Vec::new();
    }
    vec![Section::new("Processes", dictionary_table(resident_rows))]
}

pub struct GpuMemoryUse {
    pub processes: SubscribedSnapshot<GpuProcesses>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum GpuMemoryUseMessage {
    Processes(SnapshotFetch<GpuProcesses>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for GpuMemoryUseMessage {
    fn from(message: NodeStateMessage) -> Self {
        GpuMemoryUseMessage::State(message)
    }
}

impl GpuMemoryUse {
    fn title(&self, device: &GpuDevice) -> &'static str {
        match device.memory() {
            Some(GpuMemory::SharedWithSystem { .. }) => GPU_MEMORY_NAME,
            Some(GpuMemory::Dedicated(_)) | None => "VRAM",
        }
    }
}

impl PanelNode for GpuMemoryUse {
    type Message = GpuMemoryUseMessage;
    type Input<'input> = PlacedReading<'input, GpuDevice>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: PlacedReading<'node, GpuDevice>,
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
                    GpuMemory::SharedWithSystem(shared) => panel_text(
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

        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.title(input.reading))
                    .icon(move |_engagement| icon_view(config))
                    .value(value_view(config, input.reading))
                    .toggles(self.state.toggles(config)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => PanelItem::new(icon_view(config))
                .value(value_view(config, input.reading))
                .view(&self.state, config),
            NodePlace::Handle(_) => value_view(config, input.reading),
        }
    }

    fn update(
        &mut self,
        message: GpuMemoryUseMessage,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<GpuMemoryUseMessage> {
        match message {
            GpuMemoryUseMessage::Processes(delivery) => {
                self.processes.receive(delivery, clock);
                NodeAction::None
            }
            GpuMemoryUseMessage::State(message) => self.state.update(message),
        }
    }
}

impl HoverCarded for GpuMemoryUse {
    type CardInput<'input> = PlacedReading<'input, GpuDevice>;

    fn name(&self) -> NodeName {
        NodeName::fixed(GPU_MEMORY_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let device = input.reading;
        let sections = 'sections: {
            let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
                break 'sections Vec::new();
            };
            let memory_sections = match device.memory() {
                Some(memory) => snapshot.hover_card_with(gpu_memory_sections(&memory)),
                None => Vec::new(),
            };
            memory_sections
                .into_iter()
                .chain(self.processes.sections_described_by(gpu_processes_sections))
                .collect()
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
