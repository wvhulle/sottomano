use std::{collections::BTreeMap, time::Duration};

use chrono::TimeDelta;
use serde::{Deserialize, Serialize};

use crate::{configured_quantities::ConfiguredTimeDelta, severity::SeverityLimits};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct FocusSessionConfig {
    #[serde(with = "crate::friendly_duration")]
    pub idle_detection_delay: Duration,
    #[serde(with = "crate::friendly_time_delta")]
    pub shortest_counted_focus: TimeDelta,
    #[serde(with = "crate::friendly_time_delta")]
    pub idle_after: TimeDelta,
    pub session_length: SeverityLimits<ConfiguredTimeDelta>,
    #[serde(with = "crate::friendly_time_delta")]
    pub warning_snooze: TimeDelta,
    pub switches_per_hour: SeverityLimits<u32>,
    pub switch_heat: SwitchHeatConfig,
    #[serde(with = "crate::friendly_time_delta")]
    pub history_retention: TimeDelta,
    pub screen_daily_budget_minutes: Option<u32>,
    pub app_daily_budget_minutes: BTreeMap<String, u32>,
    pub project_daily_budget_minutes: BTreeMap<String, u32>,
}

impl Default for FocusSessionConfig {
    fn default() -> Self {
        Self {
            idle_detection_delay: Duration::from_secs(30),
            shortest_counted_focus: TimeDelta::seconds(1),
            idle_after: TimeDelta::minutes(3),
            session_length: SeverityLimits {
                warning: TimeDelta::minutes(45),
                critical: TimeDelta::minutes(90),
            }
            .converted(),
            warning_snooze: TimeDelta::minutes(15),
            switches_per_hour: SeverityLimits {
                warning: 100,
                critical: 300,
            },
            switch_heat: SwitchHeatConfig::default(),
            history_retention: TimeDelta::days(400),
            screen_daily_budget_minutes: None,
            app_daily_budget_minutes: BTreeMap::new(),
            project_daily_budget_minutes: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SwitchHeatConfig {
    #[serde(with = "crate::friendly_time_delta")]
    pub span: TimeDelta,
    pub warning: u32,
    pub critical: u32,
}

impl Default for SwitchHeatConfig {
    fn default() -> Self {
        Self {
            span: TimeDelta::minutes(30),
            warning: 20,
            critical: 32,
        }
    }
}
