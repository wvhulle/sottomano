use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PowerIndicatorKey {
    PowerProfile,
    BatteryCharge,
    PowerFlow,
    BatteryTimeLeft,
}

impl Display for PowerIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            PowerIndicatorKey::PowerProfile => "Power profile",
            PowerIndicatorKey::BatteryCharge => "Charge",
            PowerIndicatorKey::PowerFlow => "Power flow",
            PowerIndicatorKey::BatteryTimeLeft => "Time left",
        })
    }
}
