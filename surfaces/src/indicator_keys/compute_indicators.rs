use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        amd_x3d_cache_preference::X3dCachePreferenceSource,
        cpu_busy_processes::CpuBusyProcessesSource,
        cpu_clock_frequency::CpuClockSource,
        cpu_core_loads::{CpuCoreLoadsSource, CpuUsageSource},
        cpu_temperature::CpuTemperatureSource,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ComputeIndicatorKey {
    CpuLoad,
    CpuProcessLoad,
    CpuChipletLoad,
    CpuFrequency,
    CpuClockLimits,
    CpuTemperature,
    CpuPowerDraw,
    CpuIdentity,
    X3dCacheMode,
}

impl Display for ComputeIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ComputeIndicatorKey::CpuLoad => CpuUsageSource::NAME,
            ComputeIndicatorKey::CpuProcessLoad => CpuBusyProcessesSource::NAME,
            ComputeIndicatorKey::CpuChipletLoad => CpuCoreLoadsSource::NAME,
            ComputeIndicatorKey::CpuFrequency => CpuClockSource::NAME,
            ComputeIndicatorKey::CpuClockLimits => "CPU clock limits",
            ComputeIndicatorKey::CpuTemperature => CpuTemperatureSource::NAME,
            ComputeIndicatorKey::CpuPowerDraw => "CPU power draw",
            ComputeIndicatorKey::CpuIdentity => "CPU model",
            ComputeIndicatorKey::X3dCacheMode => X3dCachePreferenceSource::NAME,
        })
    }
}
