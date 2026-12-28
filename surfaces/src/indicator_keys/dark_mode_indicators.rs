use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DarkModeIndicatorKey {
    ColorScheme,
    AutoSwitch,
    SunriseOffset,
    SunsetOffset,
}

impl Display for DarkModeIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            DarkModeIndicatorKey::ColorScheme => "Color scheme",
            DarkModeIndicatorKey::AutoSwitch => "Dark mode auto-switch",
            DarkModeIndicatorKey::SunriseOffset => "Sunrise offset",
            DarkModeIndicatorKey::SunsetOffset => "Sunset offset",
        })
    }
}
