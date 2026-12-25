pub mod reachability;

use serde::{Deserialize, Serialize};

use self::reachability::ReachabilityConfig;
use crate::{event_sounds::PresenceSounds, percentage::Percentage, severity::SeverityLimits};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkMenuConfig {
    pub reachability: ReachabilityConfig,
    pub bluetooth: BluetoothGroupConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct BluetoothGroupConfig {
    pub device_battery: SeverityLimits<Percentage>,
    pub sounds: PresenceSounds,
}

impl Default for BluetoothGroupConfig {
    fn default() -> Self {
        Self {
            device_battery: SeverityLimits {
                warning: Percentage::known(20),
                critical: Percentage::known(10),
            },
            sounds: PresenceSounds::default(),
        }
    }
}
