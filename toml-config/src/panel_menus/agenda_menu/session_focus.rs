use std::{collections::BTreeMap, time::Duration};

use chrono::TimeDelta;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SessionFocusConfig {
    #[serde(with = "crate::friendly_duration")]
    pub idle_detection_delay: Duration,
    #[serde(with = "crate::friendly_time_delta")]
    pub shortest_counted_focus: TimeDelta,
    #[serde(with = "crate::friendly_time_delta")]
    pub idle_after: TimeDelta,
    #[serde(with = "crate::friendly_time_delta")]
    pub session_warning: TimeDelta,
    #[serde(with = "crate::friendly_time_delta")]
    pub session_critical: TimeDelta,
    #[serde(with = "crate::friendly_time_delta")]
    pub warning_snooze: TimeDelta,
    pub switches_per_hour_warning: u32,
    pub switches_per_hour_critical: u32,
    #[serde(with = "crate::friendly_time_delta")]
    pub switch_heat_span: TimeDelta,
    pub switch_heat_warning: u32,
    pub switch_heat_critical: u32,
    pub screen_daily_budget_minutes: Option<u32>,
    pub app_daily_budget_minutes: BTreeMap<String, u32>,
    pub project_daily_budget_minutes: BTreeMap<String, u32>,
}

impl Default for SessionFocusConfig {
    fn default() -> Self {
        Self {
            idle_detection_delay: Duration::from_secs(30),
            shortest_counted_focus: TimeDelta::seconds(1),
            idle_after: TimeDelta::minutes(3),
            session_warning: TimeDelta::minutes(45),
            session_critical: TimeDelta::minutes(90),
            warning_snooze: TimeDelta::minutes(15),
            switches_per_hour_warning: 100,
            switches_per_hour_critical: 300,
            switch_heat_span: TimeDelta::minutes(30),
            switch_heat_warning: 20,
            switch_heat_critical: 32,
            screen_daily_budget_minutes: None,
            app_daily_budget_minutes: BTreeMap::new(),
            project_daily_budget_minutes: BTreeMap::new(),
        }
    }
}
