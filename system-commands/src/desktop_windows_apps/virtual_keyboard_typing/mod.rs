mod typed_key_keymap;
mod virtual_keyboard_connection;

use std::io;

use tokio::task::{JoinError, spawn_blocking};
use wayland_client::{ConnectError, DispatchError, globals::GlobalError};

use self::virtual_keyboard_connection::VirtualKeyboardConnection;

#[derive(Debug, thiserror::Error)]
pub enum VirtualKeyboardTypingError {
    #[error("cannot connect to the Wayland compositor")]
    CompositorUnreachable(#[from] ConnectError),
    #[error("the Wayland compositor does not list its globals")]
    GlobalsNotListed(#[from] GlobalError),
    #[error("the Wayland compositor has no seat")]
    NoSeat,
    #[error("the Wayland compositor does not offer zwp_virtual_keyboard_manager_v1")]
    ProtocolNotOffered,
    #[error("cannot write the keymap of the virtual keyboard")]
    KeymapNotWritten(#[source] io::Error),
    #[error("the Wayland connection failed while typing")]
    ConnectionLost(#[from] DispatchError),
    #[error("the typing task stopped early")]
    TypingTaskStopped(#[from] JoinError),
}

pub async fn type_into_focused_field(text: String) -> Result<(), VirtualKeyboardTypingError> {
    spawn_blocking(move || VirtualKeyboardConnection::connect()?.type_text(&text)).await?
}
