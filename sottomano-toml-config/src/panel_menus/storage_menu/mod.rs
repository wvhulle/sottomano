use serde::{Deserialize, Serialize};

use super::hardware_menu::temperature_sensors::SensorConfig;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageMenuConfig {
    pub physical_drive: PhysicalDriveGroupConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PhysicalDriveGroupConfig {
    pub temperature_sensors: SensorConfig,
}
