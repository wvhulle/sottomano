use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppLauncherConfig {
    pub maximum_frequent_apps: usize,
}

impl Default for AppLauncherConfig {
    fn default() -> Self {
        Self {
            maximum_frequent_apps: 8,
        }
    }
}
