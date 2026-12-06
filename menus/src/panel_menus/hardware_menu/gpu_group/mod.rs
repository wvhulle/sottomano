use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use self::{
    gpu_clock_speed::GpuCoreClock, gpu_load::GpuLoad, gpu_memory_use::GpuMemoryUse,
    gpu_power::GpuPower, gpu_temperature::GpuTemperature,
};
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedGroup, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod gpu_clock_speed;
mod gpu_device_access;
mod gpu_device_sections;
mod gpu_load;
mod gpu_memory_use;
mod gpu_power;
mod gpu_temperature;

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

pub struct GpuCard<'model> {
    pub gpu: &'model GpuGroup,
    pub bus: &'model PciBusId,
    pub device: &'model GpuDevice,
}

impl<'model> PanelNode<'model> for GpuCard<'model> {
    type Message = GpuMessage;
    type Interaction = GpuInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        let position = self
            .gpu
            .devices
            .keys()
            .position(|bus| bus == self.bus)
            .expect("a listed GPU is one of the group's devices");
        NodeName::numbered_namesakes(
            self.gpu
                .devices
                .values()
                .map(|device| device.model.names.preferred_name().to_owned()),
        )
        .swap_remove(position)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::CubeTransparent(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let gpu = self.gpu;
        let bus = self.bus;
        let device = self.device;
        vec![
            ErasedIndicator(GpuLoad { gpu, bus, device }).into(),
            ErasedIndicator(GpuCoreClock { gpu, bus, device }).into(),
            ErasedIndicator(GpuMemoryUse { gpu, bus, device }).into(),
            ErasedIndicator(GpuTemperature { bus, device }).into(),
            ErasedIndicator(GpuPower { bus, device }).into(),
        ]
    }
}

impl<'model> IndicatorGroup<'model> for GpuCard<'model> {
    type Headline = ErasedIndicator<GpuLoad<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        gpu_group_identity(self.bus)
    }

    fn headline(&self) -> ErasedIndicator<GpuLoad<'model>> {
        ErasedIndicator(GpuLoad {
            gpu: self.gpu,
            bus: self.bus,
            device: self.device,
        })
    }
}

impl GpuGroup {
    pub fn group_nodes(&self) -> impl Iterator<Item = ErasedNode<'_>> {
        self.devices
            .iter()
            .filter(|(_, device)| device.runtime_power == GpuRuntimePower::Awake)
            .map(move |(bus, device)| {
                ErasedGroup(GpuCard {
                    gpu: self,
                    bus,
                    device,
                })
                .into()
            })
    }
}
