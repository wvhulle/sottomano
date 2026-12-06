#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum MtpDeviceFailure {
    #[error("object not found on the device")]
    NotFound,
    #[error("stale object handle")]
    StaleHandle,
    #[error("device refused access")]
    AccessDenied,
    #[error("device is held exclusively by another process")]
    ExclusiveAccess,
    #[error("permission denied accessing the device")]
    PermissionDenied,
    #[error("operation not supported by the device")]
    Unsupported,
    #[error("device busy")]
    Busy,
    #[error("device storage full")]
    StorageFull,
    #[error("device operation cancelled")]
    Cancelled,
    #[error("device disconnected")]
    Disconnected,
    #[error("device was reset to recover from a wedged cancel")]
    DeviceReset,
    #[error("device operation timed out")]
    TimedOut,
    #[error("no device found")]
    NoDevice,
    #[error("name is {units} UTF-16 code units long; MTP names hold at most 254")]
    NameTooLong { units: usize },
    #[error("device sent data that cannot be interpreted")]
    InvalidData,
    #[error("device input or output failed")]
    InputOutput,
    #[error("an object with that name already exists")]
    AlreadyExists,
    #[error("device reported an unclassified failure")]
    Unclassified,
}

impl From<mtp_rs::Error> for MtpDeviceFailure {
    fn from(device_error: mtp_rs::Error) -> Self {
        match device_error {
            mtp_rs::Error::NotFound => Self::NotFound,
            mtp_rs::Error::StaleHandle => Self::StaleHandle,
            mtp_rs::Error::AccessDenied => Self::AccessDenied,
            mtp_rs::Error::ExclusiveAccess => Self::ExclusiveAccess,
            mtp_rs::Error::PermissionDenied => Self::PermissionDenied,
            mtp_rs::Error::Unsupported => Self::Unsupported,
            mtp_rs::Error::Busy => Self::Busy,
            mtp_rs::Error::StorageFull => Self::StorageFull,
            mtp_rs::Error::Cancelled => Self::Cancelled,
            mtp_rs::Error::Disconnected => Self::Disconnected,
            mtp_rs::Error::DeviceReset => Self::DeviceReset,
            mtp_rs::Error::Timeout => Self::TimedOut,
            mtp_rs::Error::NoDevice => Self::NoDevice,
            mtp_rs::Error::NameTooLong { units } => Self::NameTooLong { units },
            mtp_rs::Error::InvalidData { .. } => Self::InvalidData,
            mtp_rs::Error::Io { .. } => Self::InputOutput,
            mtp_rs::Error::AlreadyExists => Self::AlreadyExists,
            _ => Self::Unclassified,
        }
    }
}
