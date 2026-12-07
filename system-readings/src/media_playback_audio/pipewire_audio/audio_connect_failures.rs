use std::io;

use tokio::sync::oneshot;

use crate::SourcePresence;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PipewireRefusal {
    #[error("creation failed")]
    CreationFailed,
    #[error("out of memory")]
    NoMemory,
    #[error("wrong proxy type")]
    WrongProxyType,
    #[error("SPA operation failed")]
    SpaOperationFailed,
}

impl From<pipewire::Error> for PipewireRefusal {
    fn from(pipewire_error: pipewire::Error) -> Self {
        match pipewire_error {
            pipewire::Error::CreationFailed => Self::CreationFailed,
            pipewire::Error::NoMemory => Self::NoMemory,
            pipewire::Error::WrongProxyType => Self::WrongProxyType,
            pipewire::Error::SpaError(_) => Self::SpaOperationFailed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AudioConnectError {
    #[error("the PipeWire socket is missing")]
    SocketMissing,
    #[error("PipeWire disconnected")]
    Disconnected,
    #[error("cannot start the pipewire thread: {0}")]
    ThreadNotStarted(io::ErrorKind),
    #[error("pipewire thread ended before connecting")]
    ThreadEndedBeforeConnecting,
    #[error("pipewire refused the connection: {0}")]
    PipewireRefused(PipewireRefusal),
}

impl From<io::Error> for AudioConnectError {
    fn from(spawn_failure: io::Error) -> Self {
        Self::ThreadNotStarted(spawn_failure.kind())
    }
}

impl From<oneshot::error::RecvError> for AudioConnectError {
    fn from(_: oneshot::error::RecvError) -> Self {
        Self::ThreadEndedBeforeConnecting
    }
}

impl From<pipewire::Error> for AudioConnectError {
    fn from(pipewire_error: pipewire::Error) -> Self {
        Self::PipewireRefused(PipewireRefusal::from(pipewire_error))
    }
}

impl From<AudioConnectError> for SourcePresence {
    fn from(failure: AudioConnectError) -> Self {
        match failure {
            AudioConnectError::SocketMissing | AudioConnectError::Disconnected => {
                SourcePresence::Absent
            }
            _ => SourcePresence::Present,
        }
    }
}
