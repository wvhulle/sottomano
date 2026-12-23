use std::path::Path;

use futures::{Stream, StreamExt, TryStreamExt};

use crate::{
    ReadCadence, Source,
    battery_power_profiles::power_profiles_daemon::active_profile_changes,
    blocking_background_work::blocking_poll,
    cpu_memory_compute::{core_device, cpu_root_device},
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure},
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        sysfs_attribute_reads::{FileReadError, KernelReportError, read_trimmed},
        udev_device_attributes::DeviceAttributes,
    },
};

const PLATFORM_PROFILE: &str = "/sys/firmware/acpi";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KernelSetting {
    Exposed(String),
    NotExposed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoostSetting {
    On,
    Off,
    NotExposed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuTuning {
    pub driver: String,
    pub driver_mode: KernelSetting,
    pub governor: KernelSetting,
    pub energy_preference: KernelSetting,
    pub available_energy_preferences: Vec<String>,
    pub boost: BoostSetting,
    pub platform_profile: KernelSetting,
    pub platform_profile_choices: Vec<String>,
}

fn listed_words(word_list: &str) -> Vec<String> {
    word_list.split_whitespace().map(str::to_owned).collect()
}

fn read_cpu_tuning() -> Result<CpuTuning, FileReadError> {
    let policy = core_device(0).ok_or(KernelReportError::CpuFrequenciesAbsent)?;
    let policy_text = |attribute: &str| policy.attribute_text(&format!("cpufreq/{attribute}"));
    let cpu_root = cpu_root_device();
    let root_text = |attribute: &str| {
        cpu_root
            .as_ref()
            .and_then(|root| root.attribute_text(attribute))
    };
    let platform_profile_text =
        |attribute: &str| read_trimmed(Path::new(PLATFORM_PROFILE).join(attribute));
    Ok(CpuTuning {
        driver: policy_text("scaling_driver").ok_or(KernelReportError::CpuFrequenciesAbsent)?,
        driver_mode: ["amd_pstate/status", "intel_pstate/status"]
            .into_iter()
            .find_map(root_text)
            .map_or(KernelSetting::NotExposed, KernelSetting::Exposed),
        governor: policy_text("scaling_governor")
            .map_or(KernelSetting::NotExposed, KernelSetting::Exposed),
        energy_preference: policy_text("energy_performance_preference")
            .map_or(KernelSetting::NotExposed, KernelSetting::Exposed),
        available_energy_preferences: policy_text("energy_performance_available_preferences")
            .as_deref()
            .map(listed_words)
            .unwrap_or_default(),
        boost: match root_text("cpufreq/boost").as_deref() {
            Some("1") => BoostSetting::On,
            Some(_) => BoostSetting::Off,
            None => BoostSetting::NotExposed,
        },
        platform_profile: platform_profile_text("platform_profile")
            .map_or(KernelSetting::NotExposed, KernelSetting::Exposed),
        platform_profile_choices: platform_profile_text("platform_profile_choices")
            .as_deref()
            .map(listed_words)
            .unwrap_or_default(),
    })
}

#[derive(Debug, Clone, Hash)]
pub struct CpuTuningSource {
    pub system_bus: SystemBus,
}

impl Source for CpuTuningSource {
    type Value = CpuTuning;
    type SourceError = FileReadError;

    const NAME: &'static str = "CPU tuning";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<CpuTuning, Self::SourceError>> + Send + 'static {
        let system_bus = self.system_bus;
        active_profile_changes(system_bus.connection)
            .map_err(ChangeWatchFailure::from)
            .triggered_rereads(|| blocking_poll(read_cpu_tuning))
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
