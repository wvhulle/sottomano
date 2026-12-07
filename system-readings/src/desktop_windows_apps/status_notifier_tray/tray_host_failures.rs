use system_tray::error::Error as TrayLibraryError;
use zbus::{fdo, zvariant};

use crate::SourcePresence;

#[derive(Debug, Clone, thiserror::Error)]
pub enum TrayHostFailure {
    #[error("tray item properties lack the {0} field")]
    MissingProperty(&'static str),
    #[error("tray event channel closed")]
    EventChannelClosed,
    #[error("tray host d-bus call failed: {0}")]
    Bus(#[from] zbus::Error),
    #[error("tray host d-bus method failed: {0}")]
    BusMethod(#[from] fdo::Error),
    #[error("tray item value has an unexpected shape: {0}")]
    ValueShape(#[from] zvariant::Error),
    #[error("tray item data invalid: {0}")]
    InvalidData(&'static str),
}

impl From<TrayLibraryError> for TrayHostFailure {
    fn from(library_error: TrayLibraryError) -> Self {
        match library_error {
            TrayLibraryError::MissingProperty(property) => Self::MissingProperty(property),
            TrayLibraryError::EventSend(_) => Self::EventChannelClosed,
            TrayLibraryError::ZBus(bus_error) => Self::Bus(bus_error),
            TrayLibraryError::ZBusFdo(method_error) => Self::BusMethod(method_error),
            TrayLibraryError::ZBusVariant(value_error) => Self::ValueShape(value_error),
            TrayLibraryError::InvalidData(invalid_part) => Self::InvalidData(invalid_part),
        }
    }
}

impl From<TrayHostFailure> for SourcePresence {
    fn from(_failure: TrayHostFailure) -> Self {
        SourcePresence::Present
    }
}
