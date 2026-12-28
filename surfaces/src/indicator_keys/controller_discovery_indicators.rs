use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ControllerDiscoveryIndicatorKey {
    Failure,
}

impl Display for ControllerDiscoveryIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ControllerDiscoveryIndicatorKey::Failure => "Controller discovery",
        })
    }
}
