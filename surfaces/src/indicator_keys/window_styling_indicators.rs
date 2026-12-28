use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WindowStylingIndicatorKey {
    CornerRadius,
    Gaps,
    Xray,
    SwitchHeat,
}

impl WindowStylingIndicatorKey {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            WindowStylingIndicatorKey::CornerRadius => "Window corner radius",
            WindowStylingIndicatorKey::Gaps => "Window gaps",
            WindowStylingIndicatorKey::Xray => "X-ray",
            WindowStylingIndicatorKey::SwitchHeat => "Switch heat",
        }
    }
}

impl Display for WindowStylingIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.title())
    }
}
