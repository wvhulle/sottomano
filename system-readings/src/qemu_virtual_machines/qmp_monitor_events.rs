use std::{io, path::Path};

use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines},
    net::{
        UnixStream,
        unix::{OwnedReadHalf, OwnedWriteHalf},
    },
};

const CAPABILITIES_COMMAND: &[u8] = b"{\"execute\":\"qmp_capabilities\"}\n";
const QUERY_STATUS_COMMAND: &[u8] = b"{\"execute\":\"query-status\"}\n";
const POWERDOWN_COMMAND: &[u8] = b"{\"execute\":\"system_powerdown\"}\n";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuestRunState {
    Running,
    Paused,
    ShuttingDown,
    Unreported,
}

fn run_state_of_status(status: &str) -> GuestRunState {
    match status {
        "running" => GuestRunState::Running,
        "shutdown" => GuestRunState::ShuttingDown,
        _ => GuestRunState::Paused,
    }
}

fn run_state_of_event(event_name: &str) -> Option<GuestRunState> {
    match event_name {
        "STOP" | "SUSPEND" => Some(GuestRunState::Paused),
        "RESUME" | "RESET" | "WAKEUP" => Some(GuestRunState::Running),
        "POWERDOWN" | "SHUTDOWN" => Some(GuestRunState::ShuttingDown),
        _ => None,
    }
}

#[must_use]
pub(crate) fn run_state_of_message(message_line: &str) -> Option<GuestRunState> {
    let message: Value = serde_json::from_str(message_line)
        .inspect_err(|json_failure| {
            tracing::warn!(?message_line, error = %json_failure, "qmp: invalid json message");
        })
        .ok()?;
    if let Some(event_name) = message.get("event").and_then(Value::as_str) {
        return run_state_of_event(event_name);
    }
    message
        .get("return")?
        .get("status")
        .and_then(Value::as_str)
        .map(run_state_of_status)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QmpMessageKind {
    CommandReply,
    AsynchronousEvent,
}

impl From<&str> for QmpMessageKind {
    fn from(message_line: &str) -> Self {
        match serde_json::from_str::<Value>(message_line) {
            Ok(message) if message.get("return").is_some() || message.get("error").is_some() => {
                QmpMessageKind::CommandReply
            }
            _ => QmpMessageKind::AsynchronousEvent,
        }
    }
}

struct QmpSession {
    replies: Lines<BufReader<OwnedReadHalf>>,
    commands: OwnedWriteHalf,
}

impl QmpSession {
    async fn negotiated(socket_path: &Path) -> io::Result<Self> {
        let (read_half, commands) = UnixStream::connect(socket_path).await?.into_split();
        let mut session = Self {
            replies: BufReader::new(read_half).lines(),
            commands,
        };
        session.next_message().await?;
        session.commands.write_all(CAPABILITIES_COMMAND).await?;
        session.reply_skipping_events().await?;
        Ok(session)
    }

    async fn next_message(&mut self) -> io::Result<String> {
        self.replies
            .next_line()
            .await?
            .ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))
    }

    async fn reply_skipping_events(&mut self) -> io::Result<String> {
        loop {
            let message_line = self.next_message().await?;
            if QmpMessageKind::from(message_line.as_str()) == QmpMessageKind::CommandReply {
                return Ok(message_line);
            }
        }
    }
}

pub async fn query_qmp_run_state(socket_path: &Path) -> io::Result<GuestRunState> {
    let mut session = QmpSession::negotiated(socket_path).await?;
    session.commands.write_all(QUERY_STATUS_COMMAND).await?;
    let reply = session.reply_skipping_events().await?;
    Ok(run_state_of_message(&reply).unwrap_or(GuestRunState::Unreported))
}

pub async fn send_qmp_powerdown(socket_path: &Path) -> io::Result<()> {
    let mut session = QmpSession::negotiated(socket_path).await?;
    session.commands.write_all(POWERDOWN_COMMAND).await?;
    session.reply_skipping_events().await?;
    Ok(())
}
