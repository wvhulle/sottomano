use sottomano_pipewire_session::SessionConnectError;

use crate::SourcePresence;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AudioConnectError {
    #[error("the PipeWire socket is missing")]
    SocketMissing,
    #[error("PipeWire disconnected")]
    Disconnected,
    #[error("{0}")]
    Session(#[from] SessionConnectError),
}

impl From<AudioConnectError> for SourcePresence {
    fn from(failure: AudioConnectError) -> Self {
        match failure {
            AudioConnectError::SocketMissing | AudioConnectError::Disconnected => {
                SourcePresence::Absent
            }
            AudioConnectError::Session(_) => SourcePresence::Present,
        }
    }
}
