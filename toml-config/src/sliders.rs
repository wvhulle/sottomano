use serde::{Deserialize, Serialize};

use crate::percentage::Percentage;

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SlidersConfig {
    pub scroll_step: Percentage,
}

impl Default for SlidersConfig {
    fn default() -> Self {
        Self {
            scroll_step: Percentage::known(5),
        }
    }
}
