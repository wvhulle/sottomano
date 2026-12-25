use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{configured_quantities::ConfiguredDuration, severity::SeverityLimits};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RamGrowthConfig {
    #[serde(with = "crate::friendly_duration")]
    pub trend_window: Duration,
    pub full_within: SeverityLimits<ConfiguredDuration>,
}

impl Default for RamGrowthConfig {
    fn default() -> Self {
        Self {
            trend_window: Duration::from_mins(2),
            full_within: SeverityLimits {
                warning: Duration::from_mins(5),
                critical: Duration::from_mins(1),
            }
            .converted(),
        }
    }
}
