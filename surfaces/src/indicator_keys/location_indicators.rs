use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{Source, weather::situo_location_fix::LocationUpdateSource};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LocationIndicatorKey {
    LocationSource,
    Place,
    Estimate,
    Radio,
    Updates,
}

impl Display for LocationIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            LocationIndicatorKey::LocationSource => LocationUpdateSource::NAME,
            LocationIndicatorKey::Place => "Place",
            LocationIndicatorKey::Estimate => "Estimate",
            LocationIndicatorKey::Radio => "Radio",
            LocationIndicatorKey::Updates => "Updates",
        })
    }
}
