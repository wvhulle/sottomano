use chrono::TimeDelta;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct RainAlertsConfig {
    #[serde(with = "crate::friendly_time_delta")]
    pub lead_time: TimeDelta,
    pub minimum_millimeters_per_hour: f64,
    pub heavy_millimeters_per_hour: f64,
}

pub const DEFAULT_RAIN_ALERTS: RainAlertsConfig = RainAlertsConfig {
    lead_time: TimeDelta::minutes(15),
    minimum_millimeters_per_hour: 0.5,
    heavy_millimeters_per_hour: 4.0,
};

impl Default for RainAlertsConfig {
    fn default() -> Self {
        DEFAULT_RAIN_ALERTS
    }
}
