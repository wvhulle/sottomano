use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::IndicatorGroupTitle,
};
use sottomano_toml_config::Config;

use self::{
    gpu_clock_row::GpuClockRow, gpu_load_row::GpuLoadRow, gpu_memory_row::GpuMemoryRow,
    gpu_power_row::GpuPowerRow, gpu_temperature_row::GpuTemperatureRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    group_menus::group_menu_state::GroupMenuState,
};
mod gpu_clock_row;
mod gpu_device_access;
mod gpu_device_rows;
mod gpu_load_row;
mod gpu_memory_row;
mod gpu_power_row;
mod gpu_temperature_row;

use std::collections::BTreeMap;

use gpu_device_access::{GpuDevice, GpuDeviceAccess};
use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    cpu_memory_compute::pci_gpu_samples::{
        GpuClocks, GpuDiscovery, GpuProcesses, GpuRuntimePower, GpuSnapshot, PciBusId,
    },
};

use crate::group_indicators::{
    snapshot_absence::AbsenceCause, subscribed_snapshot::SubscribedSnapshot,
};

fn gpu_group_identity(bus: &PciBusId) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity::durable(IndicatorGroupFamily::Gpu, bus.bus_address.clone())
}

#[derive(Default)]
pub struct GpuGroup {
    discovery: SubscribedSnapshot<GpuDiscovery>,
    devices: BTreeMap<PciBusId, GpuDevice>,
    clocks: BTreeMap<PciBusId, SubscribedSnapshot<GpuClocks>>,
    processes: BTreeMap<PciBusId, SubscribedSnapshot<GpuProcesses>>,
}

#[derive(Debug)]
pub enum GpuMessage {
    Discovered(SnapshotDelivery<GpuDiscovery>),
    RuntimePower(PciBusId, SnapshotDelivery<GpuRuntimePower>),
    Snapshot(PciBusId, SnapshotDelivery<GpuSnapshot>),
    ClocksFetched(PciBusId, SnapshotDelivery<GpuClocks>),
    ProcessesFetched(PciBusId, SnapshotDelivery<GpuProcesses>),
}

#[derive(Debug, Clone)]
pub enum GpuInteraction {
    Refresh(PciBusId),
}

impl GpuGroup {
    pub fn subscription(&self) -> Subscription<GpuMessage> {
        let runtime_powers = self.devices.keys().map(|bus| {
            snapshot_subscription::<GpuRuntimePower>(bus.clone())
                .with(bus.clone())
                .map(|(bus, sample)| GpuMessage::RuntimePower(bus, sample))
        });
        let snapshots = self
            .devices
            .iter()
            .filter(|(_, device)| device.runtime_power == GpuRuntimePower::Awake)
            .filter_map(|(bus, device)| {
                Some(
                    snapshot_subscription::<GpuSnapshot>(device.readable_handle()?.clone())
                        .with(bus.clone())
                        .map(|(bus, sample)| GpuMessage::Snapshot(bus, sample)),
                )
            });
        Subscription::batch(
            [snapshot_subscription::<GpuDiscovery>(()).map(GpuMessage::Discovered)]
                .into_iter()
                .chain(runtime_powers)
                .chain(snapshots),
        )
    }

    pub fn update(&mut self, msg: GpuMessage, clock: Clock) -> Task<GpuMessage> {
        match msg {
            GpuMessage::Discovered(sample) => {
                self.discovery.receive(sample, clock);
                let Some(discovery) = self.discovery.get() else {
                    return Task::none();
                };
                self.devices = discovery
                    .gpus
                    .iter()
                    .map(|gpu| {
                        let access = match &gpu.handle {
                            Ok(handle) => GpuDeviceAccess::Readable {
                                handle: handle.clone(),
                                snapshot: SubscribedSnapshot::default(),
                            },
                            Err(failure) => GpuDeviceAccess::Unreadable {
                                handle_failure: AbsenceCause::FetchFailed(failure.clone()),
                            },
                        };
                        let device = GpuDevice {
                            model: gpu.model.clone(),
                            access,
                            runtime_power: GpuRuntimePower::Unreported,
                        };
                        (gpu.bus.clone(), device)
                    })
                    .collect();
            }
            GpuMessage::RuntimePower(
                bus,
                SnapshotDelivery::SnapshotDelivered {
                    snapshot_fetch: Ok(power),
                    ..
                },
            ) => {
                if let Some(device) = self.devices.get_mut(&bus) {
                    device.runtime_power = power;
                }
            }
            GpuMessage::RuntimePower(..) => {}
            GpuMessage::Snapshot(bus, sample) => {
                if let Some(GpuDevice {
                    access: GpuDeviceAccess::Readable { snapshot, .. },
                    ..
                }) = self.devices.get_mut(&bus)
                {
                    snapshot.receive(sample, clock);
                }
            }
            GpuMessage::ClocksFetched(bus, fetched) => {
                self.clocks.entry(bus).or_default().receive(fetched, clock);
            }
            GpuMessage::ProcessesFetched(bus, fetched) => {
                self.processes
                    .entry(bus)
                    .or_default()
                    .receive(fetched, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: GpuInteraction) -> Task<GpuMessage> {
        match interaction {
            GpuInteraction::Refresh(bus) => self.refresh(bus),
        }
    }

    fn refresh(&self, bus: PciBusId) -> Task<GpuMessage> {
        let Some(device) = self.devices.get(&bus) else {
            return first_delivery::<GpuDiscovery>(()).map(GpuMessage::Discovered);
        };
        if device.runtime_power != GpuRuntimePower::Awake {
            return Task::none();
        }
        let Some(handle) = device.readable_handle().cloned() else {
            return first_delivery::<GpuDiscovery>(()).map(GpuMessage::Discovered);
        };
        first_delivery::<GpuSnapshot>(handle)
            .map(move |sample| GpuMessage::Snapshot(bus.clone(), sample))
    }
}

#[derive(Clone, Copy)]
pub struct GpuDeviceNode<'model> {
    pub gpu: &'model GpuGroup,
    pub bus: &'model PciBusId,
    pub device: &'model GpuDevice,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> GpuDeviceNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        gpu_group_identity(self.bus)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        self.gpu
            .devices
            .keys()
            .zip(IndicatorGroupTitle::numbered_namesakes(
                self.gpu
                    .devices
                    .values()
                    .map(|device| device.model.names.preferred_name().to_owned()),
            ))
            .find(|(bus, _)| *bus == self.bus)
            .map(|(_, group_title)| group_title)
            .expect("a listed GPU is one of the group's devices")
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.gpu.device_headline(self.bus, self.device),
        )
    }
}

impl<'model> PanelNode<'model> for GpuDeviceNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let gpu = self.gpu;
        let bus = self.bus;
        let device = self.device;
        gpu.gpu_load_rows(bus, device)
            .into_iter()
            .map(|indicator| Box::new(GpuLoadRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                gpu.gpu_clock_rows(bus, device)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(GpuClockRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                gpu.gpu_memory_rows(bus, device)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(GpuMemoryRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                GpuGroup::gpu_temperature_rows(bus, device)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(GpuTemperatureRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                GpuGroup::gpu_power_rows(bus, device)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(GpuPowerRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl GpuGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> impl Iterator<Item = BoxedNode<'model>> {
        self.devices
            .iter()
            .filter(|(_, device)| device.runtime_power == GpuRuntimePower::Awake)
            .map(move |(bus, device)| {
                Box::new(GpuDeviceNode {
                    gpu: self,
                    bus,
                    device,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
    }
}
