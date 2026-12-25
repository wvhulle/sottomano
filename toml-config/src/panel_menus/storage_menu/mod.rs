use bytesize::ByteSize;
use serde::{Deserialize, Serialize};

use super::hardware_menu::temperature_sensors::SensorConfig;
use crate::{
    configured_quantities::ConfiguredByteSize, event_sounds::PresenceSounds,
    severity::SeverityLimits,
};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageMenuConfig {
    pub filesystem: FilesystemGroupConfig,
    pub drive: DriveGroupConfig,
    pub portable_device: PortableDeviceGroupConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilesystemGroupConfig {
    pub free_space: SeverityLimits<ConfiguredByteSize>,
}

impl Default for FilesystemGroupConfig {
    fn default() -> Self {
        Self {
            free_space: SeverityLimits {
                warning: ByteSize::gb(100),
                critical: ByteSize::gb(2),
            }
            .converted(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DriveGroupConfig {
    pub temperature_sensors: SensorConfig,
    pub sounds: PresenceSounds,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PortableDeviceGroupConfig {
    pub sounds: PresenceSounds,
}
