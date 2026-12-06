use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::severity::SeverityLimits;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MemoryGrowthTrendConfig {
    #[serde(with = "crate::friendly_duration")]
    pub trend_window: Duration,
    #[serde(with = "crate::friendly_duration")]
    pub warning_when_full_within: Duration,
    #[serde(with = "crate::friendly_duration")]
    pub critical_when_full_within: Duration,
}

impl Default for MemoryGrowthTrendConfig {
    fn default() -> Self {
        Self {
            trend_window: Duration::from_mins(2),
            warning_when_full_within: Duration::from_mins(5),
            critical_when_full_within: Duration::from_mins(1),
        }
    }
}

impl From<&MemoryGrowthTrendConfig> for SeverityLimits<Duration> {
    fn from(trend_config: &MemoryGrowthTrendConfig) -> Self {
        SeverityLimits {
            warning: trend_config.warning_when_full_within,
            critical: trend_config.critical_when_full_within,
        }
    }
}
