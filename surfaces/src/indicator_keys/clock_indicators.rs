use std::fmt::{Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockIndicatorKey {
    LocalTime,
    LocalDate,
    ZoneClock {
        listed_position: usize,
        city: String,
    },
}

impl Display for ClockIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            ClockIndicatorKey::LocalTime => formatter.write_str("Local time"),
            ClockIndicatorKey::LocalDate => formatter.write_str("Local date"),
            ClockIndicatorKey::ZoneClock { city, .. } => formatter.write_str(city),
        }
    }
}
