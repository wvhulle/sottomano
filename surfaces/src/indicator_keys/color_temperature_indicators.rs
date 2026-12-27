use std::fmt::{Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ColorTemperatureIndicatorKey {
    Warmth,
    Dimming,
    SunFollow,
}

impl Display for ColorTemperatureIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ColorTemperatureIndicatorKey::Warmth => "Warmth",
            ColorTemperatureIndicatorKey::Dimming => "Screen dimming",
            ColorTemperatureIndicatorKey::SunFollow => "Sun follow",
        })
    }
}
