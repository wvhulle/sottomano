use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{percentage::Percentage, severity::SeverityLimits};

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct SystemdConfig {
    #[serde(with = "crate::friendly_duration")]
    pub slow_unit_after: Duration,
    pub slower_boot: SeverityLimits<Percentage>,
}

impl Default for SystemdConfig {
    fn default() -> Self {
        Self {
            slow_unit_after: Duration::from_secs(5),
            slower_boot: SeverityLimits {
                warning: Percentage::known(25),
                critical: Percentage::known(60),
            },
        }
    }
}
