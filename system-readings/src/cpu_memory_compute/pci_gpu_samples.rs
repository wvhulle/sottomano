use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    time::Duration,
};

use bytesize::ByteSize;
use futures::{Stream, future::join};
use serde::{Deserialize, Serialize};
use sottomano_system_ids::ProcessId;
use uom::si::{
    f64::{Power, Ratio},
    ratio::ratio,
};

pub use super::gpu_driver_readings::{
    GpuClockSpeed, GpuFanDuty, GpuPerformanceState, GpuPowerLimit, GpuPowerReading,
    GpuProcessMemory, GpuProcessName, GpuTemperatureReading, GpuTemperatureThreshold,
    SystemMemoryReading,
};
use super::{
    nvml_gpu_samples::{self, NvmlDevice},
    qmlib_gpu_sampler::{self, DrmGpuWorker},
};
use crate::{
    PolledSource, ReadCadence, ReadOnceSource, Source, SourcePresence,
    blocking_background_work::{Panicked, blocking_poll},
    source_loops::{poll_loop, read_once_loop},
    system_protocol_clients::{sysfs_attribute_reads, udev_device_attributes::DeviceAttributes},
};

const GPU_RUNTIME_POWER_POLLING: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PciBusId {
    pub bus_address: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuModel {
    pub vendor: GpuVendor,
    pub names: GpuNames,
    pub driver: String,
    pub temperature_limits: GpuTemperatureLimits,
    pub power_limit: GpuPowerLimit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuTemperatureLimits {
    pub target_max: GpuTemperatureThreshold,
    pub slowdown: GpuTemperatureThreshold,
}

impl Default for GpuTemperatureLimits {
    fn default() -> Self {
        GpuTemperatureLimits {
            target_max: GpuTemperatureThreshold::NotExposed,
            slowdown: GpuTemperatureThreshold::NotExposed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum GpuHandle {
    Nvml(NvmlDevice),
    Drm(DrmGpuWorker),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GpuNames {
    Chip(String),
    Product(String),
    ChipWithProduct { chip: String, product: String },
}

impl GpuNames {
    #[must_use]
    pub fn split_database_name(database_name: &str) -> Self {
        let Some((chip, bracketed)) = database_name.split_once(" [") else {
            return GpuNames::Chip(database_name.trim().to_owned());
        };
        let chip = chip.trim().to_owned();
        match bracketed.strip_suffix(']').map(str::trim) {
            Some(product) if !product.is_empty() && !product.contains('/') => {
                GpuNames::ChipWithProduct {
                    chip,
                    product: product.to_owned(),
                }
            }
            _ => GpuNames::Chip(chip),
        }
    }

    #[must_use]
    pub fn preferred_name(&self) -> &str {
        match self {
            GpuNames::Chip(chip) => chip,
            GpuNames::Product(product) | GpuNames::ChipWithProduct { product, .. } => product,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiscoveredGpu {
    pub bus: PciBusId,
    pub model: GpuModel,
    pub handle: Result<GpuHandle, Error>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuDiscovery {
    pub gpus: Vec<DiscoveredGpu>,
}

#[derive(Debug, Clone, Hash)]
pub struct GpuDiscoverySource;

impl Source for GpuDiscoverySource {
    type Value = GpuDiscovery;
    type SourceError = Error;

    const NAME: &'static str = "GPU discovery";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        read_once_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::ReadOnce
    }
}

impl ReadOnceSource for GpuDiscoverySource {
    async fn read_once(&self) -> Result<GpuDiscovery, Self::SourceError> {
        Ok(GpuDiscovery::bound_to_known_drivers().await)
    }
}

impl GpuDiscovery {
    async fn bound_to_known_drivers() -> GpuDiscovery {
        let (nvidia, drm) = join(
            nvml_gpu_samples::discover_nvidia_gpus(),
            qmlib_gpu_sampler::discover_drm_gpus(),
        )
        .await;
        let mut gpus: Vec<DiscoveredGpu> = nvidia.into_iter().chain(drm).collect();
        gpus.sort_by(|first, second| first.bus.cmp(&second.bus));
        GpuDiscovery { gpus }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GpuRuntimePower {
    Awake,
    Asleep,
    #[default]
    Unreported,
}

#[derive(Debug, Clone, Hash)]
pub struct GpuRuntimePowerSource {
    pub pci_bus_id: PciBusId,
}

impl Source for GpuRuntimePowerSource {
    type Value = GpuRuntimePower;
    type SourceError = sysfs_attribute_reads::FileReadError;

    const NAME: &'static str = "GPU runtime power";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for GpuRuntimePowerSource {
    const POLL_PERIOD: Duration = GPU_RUNTIME_POWER_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<GpuRuntimePower, Self::SourceError> {
        let inputs = self.pci_bus_id.clone();
        blocking_poll(move || {
            let runtime_status =
                udev::Device::from_subsystem_sysname("pci".to_owned(), inputs.bus_address.clone())
                    .inspect_err(|lookup_failure| {
                        tracing::debug!(bus = %inputs.bus_address, error = %lookup_failure, "gpu runtime power: pci function not found");
                    })
                    .ok()
                    .and_then(|function| function.attribute_text("power/runtime_status"));
            Ok(match runtime_status.as_deref() {
                Some("suspended" | "suspending") => GpuRuntimePower::Asleep,
                _ => GpuRuntimePower::Awake,
            })
        })
        .await
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Nvml(nvml_gpu_samples::Error),
    Qmlib(String),
    DeviceVanished,
    WorkerStopped,
    Panicked,
}

impl Display for Error {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Error::Nvml(error) => error.fmt(formatter),
            Error::Qmlib(message) => write!(formatter, "GPU stats: {message}"),
            Error::DeviceVanished => {
                formatter.write_str("GPU no longer listed by the DRM subsystem")
            }
            Error::WorkerStopped => formatter.write_str("GPU sampling thread stopped"),
            Error::Panicked => formatter.write_str("GPU read panicked"),
        }
    }
}

impl From<Panicked> for Error {
    fn from(Panicked: Panicked) -> Self {
        Error::Panicked
    }
}

impl From<nvml_gpu_samples::Error> for Error {
    fn from(error: nvml_gpu_samples::Error) -> Self {
        Error::Nvml(error)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuProcess {
    pub pid: ProcessId,
    pub name: GpuProcessName,
    pub resident_memory: GpuProcessMemory,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VramUsage {
    pub used: ByteSize,
    pub total: ByteSize,
}

impl VramUsage {
    #[must_use]
    pub fn fill(&self) -> Ratio {
        Ratio::new::<ratio>(self.used.as_u64() as f64 / self.total.as_u64() as f64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpuPowerDraw {
    pub draw: Power,
    pub limit: GpuPowerLimit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum GpuMemory {
    Dedicated(VramUsage),
    SharedWithSystem(SharedGpuMemory),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SharedGpuMemory {
    pub resident: ByteSize,
    pub allocated: ByteSize,
    pub system: SystemMemoryReading,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuSnapshot {
    pub vendor: GpuVendor,
    pub load: Ratio,
    pub graphics_clock: GpuClockSpeed,
    pub memory: GpuMemory,
    pub temperature: GpuTemperatureReading,
    pub power_draw: GpuPowerReading,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuVendor {
    Nvidia,
    Intel,
    Amd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuThrottleReason {
    SustainedPowerLimit,
    BurstPowerLimit,
    PeakPowerLimit,
    ProcessorHot,
    RunningAverageThermalLimit,
    Thermal,
    VoltageRegulatorCurrent,
    VoltageRegulatorThermal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuClocks {
    pub performance_state: GpuPerformanceState,
    pub graphics_clock_ceiling: GpuClockSpeed,
    pub memory_clock: GpuClockSpeed,
    pub fan: GpuFanDuty,
    pub throttle_reasons: Vec<GpuThrottleReason>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GpuProcesses {
    pub processes: Vec<GpuProcess>,
}

#[derive(Debug, Clone, Hash)]
pub struct GpuSnapshotSource {
    pub gpu_handle: GpuHandle,
}

impl Source for GpuSnapshotSource {
    type Value = GpuSnapshot;
    type SourceError = Error;

    const NAME: &'static str = "GPU load";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for GpuSnapshotSource {
    const POLL_PERIOD: Duration = GPU_RUNTIME_POWER_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<GpuSnapshot, Self::SourceError> {
        let gpu_handle = &self.gpu_handle;
        let handle = gpu_handle.clone();
        match handle {
            GpuHandle::Nvml(device) => Ok(nvml_gpu_samples::read_snapshot(device).await?),
            GpuHandle::Drm(worker) => qmlib_gpu_sampler::read_snapshot(worker).await,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct GpuClocksSource {
    pub gpu_handle: GpuHandle,
}

impl Source for GpuClocksSource {
    type Value = GpuClocks;
    type SourceError = Error;

    const NAME: &'static str = "Clocks";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for GpuClocksSource {
    const POLL_PERIOD: Duration = GPU_RUNTIME_POWER_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<GpuClocks, Self::SourceError> {
        let gpu_handle = &self.gpu_handle;
        let handle = gpu_handle.clone();
        match handle {
            GpuHandle::Nvml(device) => Ok(nvml_gpu_samples::read_clocks(device).await?),
            GpuHandle::Drm(worker) => qmlib_gpu_sampler::read_clocks(worker).await,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct GpuProcessesSource {
    pub gpu_handle: GpuHandle,
}

impl Source for GpuProcessesSource {
    type Value = GpuProcesses;
    type SourceError = Error;

    const NAME: &'static str = "Processes";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for GpuProcessesSource {
    const POLL_PERIOD: Duration = GPU_RUNTIME_POWER_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<GpuProcesses, Self::SourceError> {
        let gpu_handle = &self.gpu_handle;
        let handle = gpu_handle.clone();
        match handle {
            GpuHandle::Nvml(device) => Ok(nvml_gpu_samples::read_processes(device).await?),
            GpuHandle::Drm(worker) => qmlib_gpu_sampler::read_processes(worker).await,
        }
    }
}

impl From<Error> for SourcePresence {
    fn from(_failure: Error) -> Self {
        SourcePresence::Present
    }
}
