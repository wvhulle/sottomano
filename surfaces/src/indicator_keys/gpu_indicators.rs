use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{Source, cpu_memory_compute::pci_gpu_samples::GpuSnapshotSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum GpuIndicatorKey {
    GpuLoad,
    GpuCoreClock,
    GpuMemoryUse,
    GpuTemperature,
    GpuPower,
}

impl Display for GpuIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            GpuIndicatorKey::GpuLoad => GpuSnapshotSource::NAME,
            GpuIndicatorKey::GpuCoreClock => "GPU clock",
            GpuIndicatorKey::GpuMemoryUse => "GPU memory",
            GpuIndicatorKey::GpuTemperature => "GPU temperature",
            GpuIndicatorKey::GpuPower => "GPU power",
        })
    }
}
