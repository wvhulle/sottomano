use std::io;

use tokio_tungstenite::tungstenite::{
    Error as WebSocketError,
    error::{CapacityError, ProtocolError},
    http::StatusCode,
};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WebSocketFailure {
    #[error("connection closed normally")]
    ConnectionClosed,
    #[error("connection already closed")]
    AlreadyClosed,
    #[error("input or output failed: {0}")]
    InputOutput(io::ErrorKind),
    #[error("TLS handshake failed")]
    TlsFailed,
    #[error("space limit exceeded: {0}")]
    CapacityExceeded(CapacityError),
    #[error("protocol violation: {0}")]
    ProtocolViolated(ProtocolError),
    #[error("write buffer is full")]
    WriteBufferFull,
    #[error("text frame is not UTF-8")]
    TextNotUtf8,
    #[error("attack attempt detected")]
    AttackAttempt,
    #[error("websocket address is invalid")]
    InvalidAddress,
    #[error("handshake answered with HTTP {0}")]
    HandshakeRejected(StatusCode),
    #[error("handshake request is malformed")]
    MalformedHandshake,
}

impl From<WebSocketError> for WebSocketFailure {
    fn from(socket_error: WebSocketError) -> Self {
        match socket_error {
            WebSocketError::ConnectionClosed => Self::ConnectionClosed,
            WebSocketError::AlreadyClosed => Self::AlreadyClosed,
            WebSocketError::Io(io_error) => Self::InputOutput(io_error.kind()),
            WebSocketError::Tls(_) => Self::TlsFailed,
            WebSocketError::Capacity(capacity_error) => Self::CapacityExceeded(capacity_error),
            WebSocketError::Protocol(protocol_error) => Self::ProtocolViolated(protocol_error),
            WebSocketError::WriteBufferFull(_) => Self::WriteBufferFull,
            WebSocketError::Utf8(_) => Self::TextNotUtf8,
            WebSocketError::AttackAttempt => Self::AttackAttempt,
            WebSocketError::Url(_) => Self::InvalidAddress,
            WebSocketError::Http(response) => Self::HandshakeRejected(response.status()),
            WebSocketError::HttpFormat(_) => Self::MalformedHandshake,
        }
    }
}
