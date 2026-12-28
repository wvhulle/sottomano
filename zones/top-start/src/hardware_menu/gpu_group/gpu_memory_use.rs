use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, Liveness, NodeAction, SectionNode,
        panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        latest_source_value::LatestSourceValue,
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::{status_look::StatusLook, themed_text::panel_figures},
};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::pci_gpu_samples::{
        GpuMemory, GpuProcessMemory, GpuProcessName, GpuProcesses, GpuProcessesSource,
        GpuSnapshotSource, SharedGpuMemory, SystemMemoryReading,
    },
};
use sottomano_toml_config::Config;

use super::gpu_card::{GpuCard, GpuIndicatorMessage, GpuInput};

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

#[derive(Clone, Copy, Default)]
pub enum GpuMemoryKind {
    #[default]
    Dedicated,
    SharedWithSystem,
}

impl From<&GpuMemory> for GpuMemoryKind {
    fn from(gpu_memory: &GpuMemory) -> Self {
        match gpu_memory {
            GpuMemory::Dedicated(_) => GpuMemoryKind::Dedicated,
            GpuMemory::SharedWithSystem(_) => GpuMemoryKind::SharedWithSystem,
        }
    }
}

pub struct GpuMemoryUse {
    pub state: ChildState,
    pub memory_kind: GpuMemoryKind,
    pub processes: LatestSourceValue<GpuProcessesSource>,
    pub sections: BTreeMap<GpuMemoryUseSection, SectionNode<GpuMemoryUse>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GpuMemoryUseSection {
    Usage,
    Processes,
}

impl Default for GpuMemoryUse {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            memory_kind: GpuMemoryKind::default(),
            processes: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    GpuMemoryUseSection::Usage,
                    SectionNode::<GpuMemoryUse>::listed(
                        GpuSnapshotSource::NAME,
                        |_node, input, _config, _clock| {
                            input.device.snapshot_section(|gpu_snapshot| {
                                gpu_memory_section(&gpu_snapshot.memory)
                            })
                        },
                    ),
                ),
                (
                    GpuMemoryUseSection::Processes,
                    SectionNode::<GpuMemoryUse>::listed(
                        GpuProcessesSource::NAME,
                        |node, _input, _config, _clock| {
                            node.processes.section(gpu_processes_section)
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for GpuMemoryUse {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.memory_kind {
            GpuMemoryKind::Dedicated => "VRAM",
            GpuMemoryKind::SharedWithSystem => "GPU memory",
        })
    }
}

impl Index<GpuMemoryUseSection> for GpuMemoryUse {
    type Output = SectionNode<GpuMemoryUse>;

    fn index(&self, section: GpuMemoryUseSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for GpuMemoryUse {
    type ChildKey = GpuMemoryUseSection;
    type Child = SectionNode<GpuMemoryUse>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = GpuInput<'parent>;
    type Message = GpuIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = GpuMemoryUseSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<GpuCard> for GpuMemoryUse {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: GpuInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, GpuIndicatorMessage> {
        IconGlyph::from(Phosphor::Memory(Weight::Regular))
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
            |snapshot| {
                match &snapshot.memory {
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
                }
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
        if let GpuIndicatorMessage::Processes(delivery) = message {
            self.processes.receive(delivery, clock);
        }
        NodeAction::None
    }

    fn reading_changed(
        &mut self,
        input: GpuInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<GpuIndicatorMessage>> {
        if let Some(gpu_memory) = input.device.memory() {
            self.memory_kind = GpuMemoryKind::from(&gpu_memory);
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
            Liveness::Open => source_subscription(GpuProcessesSource {
                gpu_handle: gpu_handle.clone(),
            })
            .map(GpuIndicatorMessage::Processes),
            Liveness::Shown | Liveness::Closed => Subscription::none(),
        }
    }
}
