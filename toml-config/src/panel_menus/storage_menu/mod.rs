use serde::{Deserialize, Serialize};

use super::hardware_menu::temperature_sensors::SensorConfig;
use crate::event_sounds::PresenceSounds;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageMenuConfig {
    pub physical_drive: PhysicalDriveGroupConfig,
    pub mtp_device: MtpDeviceGroupConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PhysicalDriveGroupConfig {
    pub temperature_sensors: SensorConfig,
    pub sounds: PresenceSounds,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MtpDeviceGroupConfig {
    pub sounds: PresenceSounds,
}
