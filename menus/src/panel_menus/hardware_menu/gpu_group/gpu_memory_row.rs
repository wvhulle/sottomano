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
        GpuMemory, GpuProcessMemory, GpuProcessName, GpuProcesses, PciBusId, SharedGpuMemory,
        SystemMemoryReading,
    },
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
    pub(super) fn gpu_memory_rows<'view>(
        &'view self,
        bus: &'view PciBusId,
        device: &'view GpuDevice,
    ) -> Vec<GroupIndicator<'view>> {
        let GpuDeviceAccess::Readable { snapshot, .. } = &device.access else {
            return Vec::new();
        };
        device
            .memory()
            .map(|memory| {
                let card_memory = memory.clone();
                gpu_memory_indicator(memory)
                    .with_hover_card(Box::new(move |_| {
                        let mut sections =
                            snapshot.hover_card_with(gpu_memory_sections(&card_memory));
                        sections.extend(
                            self.processes
                                .get(bus)
                                .unwrap_or(&SubscribedSnapshot::default())
                                .sections_described_by(gpu_processes_sections),
                        );
                        sections
                    }))
                    .refreshed_by(GpuInteraction::Refresh(bus.clone()))
            })
            .into_iter()
            .collect()
    }
}

pub struct GpuMemoryRow<'model> {
    pub group: GpuDeviceNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for GpuMemoryRow<'model> {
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
                source: GpuProcesses::NAME,
            },
            liveness: Liveness::Closed,
            subscribe: move || {
                group
                    .device
                    .readable_handle()
                    .cloned()
                    .map_or_else(Subscription::none, |handle| {
                        snapshot_subscription::<GpuProcesses>(handle)
                            .with(group.bus.clone())
                            .map(|(bus, delivery)| GpuMessage::ProcessesFetched(bus, delivery))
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
