use sottomano_panel_nodes::group_indicators::{
    node_tree::{KeyedChildEvent, NodeStateMessage},
    toggle_control::ToggleMessage,
};
use sottomano_surfaces::indicator_keys::compute_indicators::ComputeIndicatorKey;
use sottomano_system_readings::{
    Source,
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::{L3CacheTraffic, L3CacheTrafficSource},
        amd_x3d_cache_preference::X3dCachePreferenceSource,
        cpu_busy_processes::{CpuBusyProcesses, CpuBusyProcessesSource},
        cpu_clock_frequency::{CpuClock, CpuClockSource},
        cpu_core_loads::{CpuCoreLoads, CpuCoreLoadsSource, CpuUsage, CpuUsageSource},
        cpu_power_draw::{CpuPower, CpuPowerSource},
        cpu_temperature::{
            CpuCoreTemperatures, CpuCoreTemperaturesSource, CpuTemperatureSource, Temperature,
        },
    },
};

#[derive(Debug, Clone)]
pub enum ComputeMessage {
    CpuClock(Result<CpuClock, <CpuClockSource as Source>::SourceError>),
    CpuTemperature(Result<Temperature, <CpuTemperatureSource as Source>::SourceError>),
    CoreLoads(Result<CpuCoreLoads, <CpuCoreLoadsSource as Source>::SourceError>),
    CacheTraffic(Result<L3CacheTraffic, <L3CacheTrafficSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<ComputeIndicatorKey, ComputeIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Debug, Clone)]
pub enum ComputeIndicatorMessage {
    Usage(Result<CpuUsage, <CpuUsageSource as Source>::SourceError>),
    BusyProcesses(Result<CpuBusyProcesses, <CpuBusyProcessesSource as Source>::SourceError>),
    CoreTemperatures(
        Result<CpuCoreTemperatures, <CpuCoreTemperaturesSource as Source>::SourceError>,
    ),
    Power(Result<CpuPower, <CpuPowerSource as Source>::SourceError>),
    CachePreference(ToggleMessage<X3dCachePreferenceSource>),
    CachePreferencePressed,
}

impl From<KeyedChildEvent<ComputeIndicatorKey, ComputeIndicatorMessage>> for ComputeMessage {
    fn from(event: KeyedChildEvent<ComputeIndicatorKey, ComputeIndicatorMessage>) -> Self {
        ComputeMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ComputeMessage {
    fn from(message: NodeStateMessage) -> Self {
        ComputeMessage::State(message)
    }
}
