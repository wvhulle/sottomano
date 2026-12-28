use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PortableDeviceIndicatorKey {
    DeviceLock,
    DeviceAccess,
    DeviceStorage { description: String },
}

impl Display for PortableDeviceIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            PortableDeviceIndicatorKey::DeviceLock => "Device lock",
            PortableDeviceIndicatorKey::DeviceAccess => "Device access",
            PortableDeviceIndicatorKey::DeviceStorage { description } => description,
        })
    }
}
