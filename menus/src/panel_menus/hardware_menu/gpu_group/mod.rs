mod gpu_clock_indicator;
mod gpu_device_access;
mod gpu_device_rows;
mod gpu_load_indicator;
mod gpu_memory_indicator;
mod gpu_power_indicator;
mod gpu_temperature_indicator;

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
