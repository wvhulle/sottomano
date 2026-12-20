use udev::Device;

use super::{
    acpi_processor_cooling::ProcessorCoolingDevices,
    core_device,
    cpu_clock_frequency::{CoreFreq, PolicyRestriction},
    cpu_root_device, intel_pstate_no_turbo,
};
use crate::system_protocol_clients::udev_device_attributes::DeviceAttributes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrequencyLimitCause {
    BoostDisabled,
    PolicyCap,
    KernelThermalCooling { level: u64, deepest: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreLimitCauses {
    pub core: u32,
    pub causes: Vec<FrequencyLimitCause>,
}

fn cpufreq_boost_enabled(core: &Device) -> Option<bool> {
    let enabled = |device: &Device| {
        device
            .attribute_text("cpufreq/boost")
            .map(|flag| flag == "1")
    };
    enabled(core)
        .or_else(|| enabled(&cpu_root_device()?))
        .or_else(intel_pstate_no_turbo::turbo_enabled)
}

pub(super) fn core_limit_causes(cores: &[CoreFreq]) -> Vec<CoreLimitCauses> {
    let cooling = ProcessorCoolingDevices::detect();
    cores
        .iter()
        .filter_map(|core| {
            let device = core_device(core.core)?;
            Some(CoreLimitCauses {
                core: core.core,
                causes: [
                    (cpufreq_boost_enabled(&device) == Some(false))
                        .then_some(FrequencyLimitCause::BoostDisabled),
                    (core.band.policy_restriction() == PolicyRestriction::Capped)
                        .then_some(FrequencyLimitCause::PolicyCap),
                    cooling.engaged_on(&device).map(|cooling| {
                        FrequencyLimitCause::KernelThermalCooling {
                            level: cooling.level,
                            deepest: cooling.deepest,
                        }
                    }),
                ]
                .into_iter()
                .flatten()
                .collect(),
            })
        })
        .collect()
}
