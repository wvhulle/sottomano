pub mod reachability;

use serde::{Deserialize, Serialize};

use self::reachability::ReachabilityConfig;
use crate::event_sounds::PresenceSounds;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkMenuConfig {
    pub reachability: ReachabilityConfig,
    pub bluetooth: BluetoothGroupConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct BluetoothGroupConfig {
    pub sounds: PresenceSounds,
}
