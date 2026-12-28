use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClockIndicatorKey {
    LocalTime,
    LocalDate,
    ZoneClock { city: String },
}

impl Display for ClockIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            ClockIndicatorKey::LocalTime => formatter.write_str("Local time"),
            ClockIndicatorKey::LocalDate => formatter.write_str("Local date"),
            ClockIndicatorKey::ZoneClock { city } => formatter.write_str(city),
        }
    }
}
