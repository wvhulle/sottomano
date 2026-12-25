use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceSwitcherConfig {
    pub preview_scale: f32,
    #[serde(with = "crate::friendly_duration")]
    pub stay_open_after_switch: Duration,
}

impl Default for WorkspaceSwitcherConfig {
    fn default() -> Self {
        Self {
            preview_scale: 0.19,
            stay_open_after_switch: Duration::from_millis(1500),
        }
    }
}
