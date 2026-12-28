use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ControllerIndicatorKey {
    Connected,
    CompositorDriving,
    Link,
    Radio,
    Battery,
    Firmware,
    UsbCable,
}

impl Display for ControllerIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ControllerIndicatorKey::Connected => "Game controller",
            ControllerIndicatorKey::CompositorDriving => "Compositor control",
            ControllerIndicatorKey::Link => "Controller lag",
            ControllerIndicatorKey::Radio => "Controller radio",
            ControllerIndicatorKey::Battery => "Controller battery",
            ControllerIndicatorKey::Firmware => "Firmware update",
            ControllerIndicatorKey::UsbCable => "USB cable",
        })
    }
}
