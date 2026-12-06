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
        GpuMemory, GpuProcessMemory, GpuProcessName, GpuProcesses, PciBusId, SharedGpuMemory,
        SystemMemoryReading,
    },
};
use sottomano_toml_config::Config;

use super::{
    GpuGroup, GpuInteraction, GpuMessage,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutGauge, ReadoutLabel},
        panel_node::{ErasedNode, Held, Indicator, PanelNode, Refresh, SharedSource},
    },
    panel_menus::{hardware_menu::gpu_group::GpuSnapshot, menu_routing::PanelMenusMessage},
};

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
    let system = Section::new(
        "System memory",
        dictionary_table(match &shared.system {
            SystemMemoryReading::Read(system) => Some(LabeledValue::new(
                "Used",
                format!(
                    "{} of {}",
                    system.used.display().iec(),
                    system.total.display().iec()
                ),
            )),
            SystemMemoryReading::Unreadable => None,
        }),
    );
    vec![buffers, system]
}

pub fn gpu_processes_sections(gpu_processes: &GpuProcesses) -> Vec<Section> {
    vec![Section::new(
        "Processes",
        dictionary_table(gpu_processes.processes.iter().filter_map(|process| {
            let GpuProcessMemory::Resident(resident) = process.resident_memory else {
                return None;
            };
            let process_label = match &process.name {
                GpuProcessName::Command(command) => command.clone(),
                GpuProcessName::Unreadable => process.pid.to_string(),
            };
            Some(LabeledValue::new(process_label, Quantity::size(resident)))
        })),
    )]
}

pub struct GpuMemoryUse<'model> {
    pub gpu: &'model GpuGroup,
    pub bus: &'model PciBusId,
    pub device: &'model GpuDevice,
}

impl<'model> PanelNode<'model> for GpuMemoryUse<'model> {
    type Message = GpuMessage;
    type Interaction = GpuInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(match self.device.memory() {
            Some(GpuMemory::SharedWithSystem { .. }) => "GPU memory",
            Some(GpuMemory::Dedicated(_)) | None => "VRAM",
        })
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Memory(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &self.device.access else {
            return Vec::new();
        };
        let device = self.device;
        let bus = self.bus;
        let memory_sections = device
            .memory()
            .map(|memory| snapshot.hover_card_with(gpu_memory_sections(&memory)))
            .unwrap_or_default();
        memory_sections
            .into_iter()
            .chain(
                self.gpu
                    .processes
                    .get(bus)
                    .map(|processes| processes.sections_described_by(gpu_processes_sections))
                    .unwrap_or_default(),
            )
            .map(ErasedNode::from)
            .chain([SharedSource::listed(GpuProcesses::NAME, move || {
                device
                    .readable_handle()
                    .cloned()
                    .map_or_else(Subscription::none, |handle| {
                        snapshot_subscription::<GpuProcesses>(handle)
                            .with(bus.clone())
                            .map(|(bus, delivery)| GpuMessage::ProcessesFetched(bus, delivery))
                            .map(PanelMenusMessage::from)
                    })
            })])
            .collect()
    }
}

impl<'model> Indicator<'model> for GpuMemoryUse<'model> {
    type Reading = GpuSnapshot;

    fn reading(&self) -> Held<'model, GpuSnapshot> {
        self.device.held_snapshot().unlisted_while_absent()
    }

    fn readout(
        &self,
        snapshot: &'model GpuSnapshot,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        match &snapshot.memory {
            GpuMemory::Dedicated(vram) => IndicatorReadout {
                gauge: ReadoutGauge::Gauged {
                    fill: vram.fill(),
                    live: vram.fill(),
                },
                ..IndicatorReadout::default()
            },
            GpuMemory::SharedWithSystem(shared) => IndicatorReadout {
                label: ReadoutLabel::Labeled(shared.allocated.display().iec_short().to_string()),
                ..IndicatorReadout::default()
            },
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<GpuMessage, GpuInteraction> {
        Refresh::Interaction(GpuInteraction::Refresh(self.bus.clone()))
    }
}
