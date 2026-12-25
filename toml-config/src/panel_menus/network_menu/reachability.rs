use std::{
    net::{IpAddr, Ipv4Addr},
    time::Duration,
};

use serde::{Deserialize, Serialize};

use crate::{configured_quantities::ConfiguredDuration, severity::SeverityLimits};

const LAST_DAY_IN_EVERY_MONTH: u8 = 28;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ReachabilityConfig {
    pub latency_target: IpAddr,
    pub latency: SeverityLimits<ConfiguredDuration>,
    pub metered_cycle_start_day: u8,
}

impl Default for ReachabilityConfig {
    fn default() -> Self {
        Self {
            latency_target: IpAddr::V4(Ipv4Addr::new(1, 1, 1, 1)),
            latency: SeverityLimits {
                warning: Duration::from_millis(100),
                critical: Duration::from_millis(300),
            }
            .converted(),
            metered_cycle_start_day: 1,
        }
    }
}

impl ReachabilityConfig {
    #[must_use]
    pub fn cycle_start_day(&self) -> u32 {
        u32::from(
            self.metered_cycle_start_day
                .clamp(1, LAST_DAY_IN_EVERY_MONTH),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_start_day_stays_within_every_month() {
        let config = ReachabilityConfig {
            metered_cycle_start_day: 31,
            ..ReachabilityConfig::default()
        };
        assert_eq!(config.cycle_start_day(), 28);
    }
}
