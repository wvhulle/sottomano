use iced::Rectangle;
use sottomano_desktop_sources::desktop_notifications::{
    freedesktop_notification_server::NotificationSignals,
    notification_data::{NotificationData, ServerEvent},
};

use crate::{
    background_runtime::layer_surfaces::ActivationTokenOutcome, hover_cards::PointerPresence,
};

#[derive(Debug, Clone)]
pub enum ReplyMessage {
    PointerEntered,
    PointerLeft,
    Edited(String),
    Submitted,
}

#[derive(Debug, Clone)]
pub enum NotificationMessage {
    Connected(NotificationSignals),
    Served(Box<NotificationData>),
    CloseRequested(u32),
    BodyClicked(u32),
    HoverChanged {
        id: u32,
        pointer_presence: PointerPresence,
    },
    Dismiss(u32),
    ActionClicked {
        id: u32,
        key: String,
    },
    DefaultActivated {
        id: u32,
        token: ActivationTokenOutcome,
    },
    Reply {
        id: u32,
        message: ReplyMessage,
    },
    OpenFile(u32),
    CopyFilePath(u32),
    ExpiryDue,
    CardsLaidOut {
        output: String,
        toast_cards: Vec<Rectangle>,
    },
    CardsSettled {
        toast_ids: Vec<u32>,
    },
}

impl From<ServerEvent> for NotificationMessage {
    fn from(event: ServerEvent) -> Self {
        match event {
            ServerEvent::Notify(data) => Self::Served(data),
            ServerEvent::CloseRequested(id) => Self::CloseRequested(id),
        }
    }
}
