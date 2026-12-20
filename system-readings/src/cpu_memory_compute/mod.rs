mod acpi_processor_cooling;
pub mod amd_l3_pmu_cache_traffic;
pub mod amd_x3d_cache_preference;
mod arm_cpuinfo_core_parts;
pub mod cpu_busy_processes;
pub mod cpu_clock_frequency;
pub mod cpu_core_deep_idle;
pub mod cpu_core_loads;
pub mod cpu_power_draw;
pub mod cpu_temperature;
pub mod cpu_topology;
mod gpu_driver_readings;
pub mod hwmon_temperature_sensors;
mod intel_hybrid_core_designs;
mod intel_pstate_no_turbo;
pub mod intel_thermal_throttle_counters;
pub mod kernel_frequency_limit_causes;
pub mod memory_growth_trend;
pub mod memory_module_temperatures;
pub mod memory_stall_pressure;
pub mod memory_usage;
pub mod nvml_gpu_samples;
pub mod pci_gpu_samples;
pub mod qmlib_gpu_sampler;
pub mod swap_paging_activity;
pub mod temperature_thresholds;

use udev::Device;

use self::cpu_clock_frequency::{CoreFreq, FrequencyBand, PreferredCoreRank};
use crate::system_protocol_clients::{
    udev_device_attributes::DeviceAttributes, udev_device_events::subsystem_devices,
};

const CPU_SUBSYSTEM: &str = "cpu";

pub(crate) struct CoreDevice {
    pub(crate) core: u32,
    pub(crate) device: Device,
}

pub(crate) fn core_devices() -> Vec<CoreDevice> {
    subsystem_devices(CPU_SUBSYSTEM)
        .inspect_err(|enumeration_failure| {
            tracing::warn!(error = %enumeration_failure, "cpu: cannot enumerate cores");
        })
        .ok()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|device| {
            Some(CoreDevice {
                core: cpu_core_index(device.sysname().to_str()?)?,
                device,
            })
        })
        .collect()
}

pub(crate) fn core_device(core: u32) -> Option<Device> {
    Device::from_subsystem_sysname(CPU_SUBSYSTEM.to_owned(), format!("cpu{core}"))
        .inspect_err(|lookup_failure| {
            tracing::debug!(%core, error = %lookup_failure, "cpu: core device not found");
        })
        .ok()
}

pub(crate) fn cpu_root_device() -> Option<Device> {
    core_device(0)?.parent()
}

pub(super) fn core_freqs() -> Vec<CoreFreq> {
    let mut cores: Vec<CoreFreq> = core_devices()
        .iter()
        .filter_map(|CoreDevice { core, device }| {
            Some(CoreFreq {
                core: *core,
                frequency: device
                    .kilohertz_attribute("cpufreq/cpuinfo_avg_freq")
                    .or_else(|| device.kilohertz_attribute("cpufreq/scaling_cur_freq"))?,
                band: FrequencyBand {
                    floor: device.kilohertz_attribute("cpufreq/scaling_min_freq")?,
                    policy_ceiling: device.kilohertz_attribute("cpufreq/scaling_max_freq")?,
                    hardware_ceiling: device.kilohertz_attribute("cpufreq/cpuinfo_max_freq")?,
                },
                preference_rank: device
                    .parsed_attribute("cpufreq/amd_pstate_prefcore_ranking")
                    .map_or(PreferredCoreRank::NotRanked, PreferredCoreRank::Ranked),
            })
        })
        .collect();
    cores.sort_by_key(|core_frequency| core_frequency.core);
    cores
}

pub(super) fn cpu_core_index(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("cpu")?;
    (!digits.is_empty() && digits.bytes().all(|digit_byte| digit_byte.is_ascii_digit()))
        .then(|| {
            digits
                .parse()
                .inspect_err(|parse_failure| {
                    tracing::warn!(?name, error = %parse_failure, "cpu topology: invalid core index");
                })
                .ok()
        })
        .flatten()
}
