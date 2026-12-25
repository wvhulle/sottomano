pub mod ram_growth;
pub mod temperature_sensors;

use std::time::Duration;

use serde::{Deserialize, Serialize};

use self::{ram_growth::RamGrowthConfig, temperature_sensors::SensorConfig};
use crate::{
    configured_quantities::{ConfiguredDuration, ConfiguredPower},
    event_sounds::PowerSounds,
    percentage::Percentage,
    severity::SeverityLimits,
};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct HardwareMenuConfig {
    pub compute: ComputeGroupConfig,
    pub memory: MemoryGroupConfig,
    pub power: PowerGroupConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PowerGroupConfig {
    pub charge: SeverityLimits<Percentage>,
    pub battery_draw: SeverityLimits<ConfiguredPower>,
    pub time_left: SeverityLimits<ConfiguredDuration>,
    pub sounds: PowerSounds,
}

impl Default for PowerGroupConfig {
    fn default() -> Self {
        Self {
            charge: SeverityLimits {
                warning: Percentage::known(30),
                critical: Percentage::known(15),
            },
            battery_draw: SeverityLimits {
                warning: ConfiguredPower::known(10),
                critical: ConfiguredPower::known(20),
            },
            time_left: SeverityLimits {
                warning: Duration::from_mins(20),
                critical: Duration::from_mins(10),
            }
            .converted(),
            sounds: PowerSounds::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ComputeGroupConfig {
    pub cpu_load: SeverityLimits<Percentage>,
    pub temperature_sensors: SensorConfig,
}

impl Default for ComputeGroupConfig {
    fn default() -> Self {
        Self {
            cpu_load: SeverityLimits {
                warning: Percentage::known(70),
                critical: Percentage::known(90),
            },
            temperature_sensors: SensorConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MemoryGroupConfig {
    pub ram_used: SeverityLimits<Percentage>,
    pub ram_growth: RamGrowthConfig,
}

impl Default for MemoryGroupConfig {
    fn default() -> Self {
        Self {
            ram_used: SeverityLimits {
                warning: Percentage::known(75),
                critical: Percentage::known(90),
            },
            ram_growth: RamGrowthConfig::default(),
        }
    }
}
