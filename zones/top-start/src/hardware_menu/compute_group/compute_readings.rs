use sottomano_panel_nodes::group_indicators::node_tree::GroupState;
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{
    cpu_memory_compute::{
        amd_l3_pmu_cache_traffic::L3CacheTrafficSource, cpu_clock_frequency::CpuClockSource,
        cpu_core_loads::CpuCoreLoadsSource, cpu_temperature::CpuTemperatureSource,
    },
    host_machine_identity::udev_hardware_identity::HostHardwareSource,
};

use super::chiplet_live_state::ChipletLiveState;

#[derive(Default)]
pub struct ComputeReadings {
    pub cpu_clock: LatestSourceValue<CpuClockSource>,
    pub temperature: LatestSourceValue<CpuTemperatureSource>,
    pub core_loads: LatestSourceValue<CpuCoreLoadsSource>,
    pub cache_traffic: LatestSourceValue<L3CacheTrafficSource>,
}

impl ComputeReadings {
    #[must_use]
    pub fn live(&self) -> ChipletLiveState<'_> {
        ChipletLiveState {
            clock: &self.cpu_clock,
            cache_traffic: &self.cache_traffic,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ComputeInput<'group> {
    pub readings: &'group ComputeReadings,
    pub hardware: &'group LatestSourceValue<HostHardwareSource>,
    pub group_state: &'group GroupState,
}
