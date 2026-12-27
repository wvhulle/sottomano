use std::fmt::{Display, Formatter, Result as FmtResult};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorIndicatorKey {
    Backlight { serial: String },
    AutoBrightness,
}

impl Display for MonitorIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            MonitorIndicatorKey::Backlight { serial } => write!(formatter, "Backlight {serial}"),
            MonitorIndicatorKey::AutoBrightness => formatter.write_str("Auto-brightness"),
        }
    }
}
