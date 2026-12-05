use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::background_work::snapshot_subscription,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::cpu_memory_compute::pci_gpu_samples::{
    GpuMemory, GpuProcessMemory, GpuProcessName, GpuProcesses, PciBusId, SharedGpuMemory,
    SystemMemoryReading,
};

use super::{
    GpuGroup, GpuInteraction, GpuMessage,
    gpu_device_access::{GpuDevice, GpuDeviceAccess},
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::IndicatorListing,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

pub fn gpu_memory_indicator<'indicator>(memory: GpuMemory) -> GroupIndicator<'indicator> {
    let name = match &memory {
        GpuMemory::Dedicated(_) => "VRAM",
        GpuMemory::SharedWithSystem { .. } => "GPU memory",
    };
    let (label, gauge) = match &memory {
        GpuMemory::Dedicated(vram) => (
            ReadoutLabel::Unlabeled,
            ReadoutGauge::Gauged {
                fill: vram.fill(),
                live: vram.fill(),
            },
        ),
        GpuMemory::SharedWithSystem(shared) => (
            ReadoutLabel::Labeled(shared.allocated.display().iec_short().to_string()),
            ReadoutGauge::Ungauged,
        ),
    };
    GroupIndicator::glyph_only(name, Phosphor::Memory(Weight::Regular).into())
        .with_readout(IndicatorReadout {
            label,
            gauge,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| gpu_memory_sections(&memory)))
}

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

impl GpuGroup {
    pub(super) fn gpu_memory_listing<'view>(
        &'view self,
        bus: &'view PciBusId,
        device: &'view GpuDevice,
    ) -> IndicatorListing<'view> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
            return IndicatorListing::Listed(Vec::new());
        };
        IndicatorListing::Listed(
            device
                .memory()
                .map(|memory| {
                    let card_memory = memory.clone();
                    gpu_memory_indicator(memory)
                        .with_hover_card(Box::new(move |_| {
                            let mut sections =
                                snapshot.hover_card_with(gpu_memory_sections(&card_memory));
                            sections.extend(
                                self.processes.get(bus).map_or_else(Vec::new, |snapshot| {
                                    snapshot.sections_described_by(gpu_processes_sections)
                                }),
                            );
                            sections
                        }))
                        .with_card_sources(move |_| {
                            device.readable_handle().cloned().map_or_else(
                                Subscription::none,
                                |handle| {
                                    snapshot_subscription::<GpuProcesses>(handle)
                                        .with(bus.clone())
                                        .map(|(bus, delivery)| {
                                            GpuMessage::ProcessesFetched(bus, delivery)
                                        })
                                        .map(PanelMenusMessage::from)
                                },
                            )
                        })
                        .refreshed_by(GpuInteraction::Refresh(bus.clone()))
                })
                .into_iter()
                .collect(),
        )
    }
}
