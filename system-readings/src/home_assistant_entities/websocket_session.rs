use std::time::Duration;

use futures::{SinkExt, StreamExt};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Error as WebSocketError, Message},
};

use super::HomeAssistantLogin;
use crate::{
    network_connectivity::internet_connectivity_gate::InternetUnreachable,
    secret_file_reads::{SecretUnreadable, read_secret},
    system_protocol_clients::{
        json_decode_failures::JsonDecodeFailure, websocket_link_failures::WebSocketFailure,
    },
};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

type HomeSocket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Debug, Clone, thiserror::Error)]
pub enum HomeAssistantFailure {
    #[error("access token: {0}")]
    TokenUnreadable(#[from] SecretUnreadable),
    #[error("server URL {0} starts with neither http:// nor https://")]
    UnsupportedScheme(String),
    #[error("websocket: {0}")]
    WebSocket(WebSocketFailure),
    #[error("access token refused: {0}")]
    AuthenticationRefused(String),
    #[error("no authentication reply")]
    NoAuthenticationReply,
    #[error("command refused: {0}")]
    CommandRefused(String),
    #[error("no reply to a command within {} seconds", COMMAND_TIMEOUT.as_secs())]
    CommandTimedOut,
    #[error("unexpected message: {0}")]
    Decode(JsonDecodeFailure),
    #[error("no label named {0} in Home Assistant")]
    LabelUnknown(String),
    #[error("{0}")]
    Offline(#[from] InternetUnreachable),
}

impl From<WebSocketError> for HomeAssistantFailure {
    fn from(socket_error: WebSocketError) -> Self {
        HomeAssistantFailure::WebSocket(WebSocketFailure::from(socket_error))
    }
}

impl From<serde_json::Error> for HomeAssistantFailure {
    fn from(decode_error: serde_json::Error) -> Self {
        HomeAssistantFailure::Decode(JsonDecodeFailure::from(decode_error))
    }
}

#[derive(Debug, Deserialize)]
pub struct CommandRefusal {
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    AuthRequired,
    AuthOk,
    AuthInvalid {
        #[serde(default)]
        message: String,
    },
    Result {
        id: CommandId,
        success: bool,
        #[serde(default)]
        result: Value,
        error: Option<CommandRefusal>,
    },
    Event {
        id: CommandId,
        event: Value,
    },
    #[serde(other)]
    Unhandled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(transparent)]
pub struct CommandId(u64);

impl CommandId {
    const FIRST: CommandId = CommandId(1);

    fn following(self) -> Self {
        CommandId(self.0 + 1)
    }
}

impl From<CommandId> for Value {
    fn from(command: CommandId) -> Self {
        Value::from(command.0)
    }
}

pub struct HomeAssistantSession {
    socket: HomeSocket,
    next_command: CommandId,
}

fn websocket_url(server_url: &str) -> Result<String, HomeAssistantFailure> {
    let trimmed_url = server_url.trim_end_matches('/');
    if let Some(host_and_path) = trimmed_url.strip_prefix("https://") {
        return Ok(format!("wss://{host_and_path}/api/websocket"));
    }
    if let Some(host_and_path) = trimmed_url.strip_prefix("http://") {
        return Ok(format!("ws://{host_and_path}/api/websocket"));
    }
    Err(HomeAssistantFailure::UnsupportedScheme(
        server_url.to_owned(),
    ))
}

async fn next_socket_message(
    socket: &mut HomeSocket,
) -> Result<ServerMessage, HomeAssistantFailure> {
    loop {
        match socket.next().await {
            None | Some(Ok(Message::Close(_))) => {
                return Err(WebSocketError::ConnectionClosed.into());
            }
            Some(Err(socket_error)) => return Err(socket_error.into()),
            Some(Ok(Message::Text(text))) => return Ok(serde_json::from_str(text.as_str())?),
            Some(Ok(
                Message::Binary(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_),
            )) => {}
        }
    }
}

async fn handshake_message(socket: &mut HomeSocket) -> Result<ServerMessage, HomeAssistantFailure> {
    match timeout(HANDSHAKE_TIMEOUT, next_socket_message(socket)).await {
        Ok(handshake_reply) => handshake_reply,
        Err(_elapsed) => Err(HomeAssistantFailure::NoAuthenticationReply),
    }
}

impl HomeAssistantSession {
    pub async fn authenticated(login: &HomeAssistantLogin) -> Result<Self, HomeAssistantFailure> {
        let access_token = read_secret(&login.access_token)?;
        let (mut socket, _) = connect_async(websocket_url(&login.server_url)?.as_str()).await?;
        let ServerMessage::AuthRequired = handshake_message(&mut socket).await? else {
            return Err(HomeAssistantFailure::NoAuthenticationReply);
        };
        socket
            .send(Message::text(
                serde_json::json!({ "type": "auth", "access_token": access_token }).to_string(),
            ))
            .await?;
        match handshake_message(&mut socket).await? {
            ServerMessage::AuthOk => Ok(Self {
                socket,
                next_command: CommandId::FIRST,
            }),
            ServerMessage::AuthInvalid { message } => {
                Err(HomeAssistantFailure::AuthenticationRefused(message))
            }
            _ => Err(HomeAssistantFailure::NoAuthenticationReply),
        }
    }

    pub async fn next_message(&mut self) -> Result<ServerMessage, HomeAssistantFailure> {
        next_socket_message(&mut self.socket).await
    }

    pub async fn command_reply<Reply: DeserializeOwned>(
        &mut self,
        command: Value,
    ) -> Result<Reply, HomeAssistantFailure> {
        let command_id = self.sent_command(command).await?;
        let replied = timeout(COMMAND_TIMEOUT, async {
            loop {
                match self.next_message().await? {
                    ServerMessage::Result {
                        id,
                        success: true,
                        result,
                        ..
                    } if id == command_id => return Ok(serde_json::from_value(result)?),
                    ServerMessage::Result { id, error, .. } if id == command_id => {
                        return Err(HomeAssistantFailure::CommandRefused(
                            error.map_or_else(String::new, |refusal| refusal.message),
                        ));
                    }
                    _ => {}
                }
            }
        })
        .await;
        match replied {
            Ok(reply) => reply,
            Err(_elapsed) => Err(HomeAssistantFailure::CommandTimedOut),
        }
    }

    pub async fn subscription(
        &mut self,
        command: Value,
    ) -> Result<CommandId, HomeAssistantFailure> {
        let subscription = self.next_command;
        self.command_reply::<Value>(command).await?;
        Ok(subscription)
    }

    async fn sent_command(
        &mut self,
        mut command: Value,
    ) -> Result<CommandId, HomeAssistantFailure> {
        let issued = self.next_command;
        self.next_command = issued.following();
        command["id"] = Value::from(issued);
        self.socket.send(Message::text(command.to_string())).await?;
        Ok(issued)
    }
}

#[cfg(test)]
mod websocket_url_tests {
    use super::websocket_url;

    #[test]
    fn http_server_becomes_plain_websocket() {
        assert_eq!(
            websocket_url("http://127.0.0.1:8123/").ok().as_deref(),
            Some("ws://127.0.0.1:8123/api/websocket")
        );
    }

    #[test]
    fn https_server_under_a_path_keeps_the_path() {
        assert_eq!(
            websocket_url("https://cloud.example.org/hass")
                .ok()
                .as_deref(),
            Some("wss://cloud.example.org/hass/api/websocket")
        );
    }
}
