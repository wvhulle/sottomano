use iced::Rectangle;
use sottomano_system_readings::desktop_notifications::{
    freedesktop_notification_server::NotificationSignals,
    notification_data::{NotificationData, ServerEvent},
};

use crate::{
    background_runtime::layer_surfaces::ActivationTokenOutcome,
    hover_cards::{IndicatorKey, PointerPresence},
    notification_toasts::toast_preferences::{AlertSound, QuietPhase, ToastArrangement},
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
    Activation(ToastActivationMessage),
    Lifecycle(ToastLifecycleMessage),
    Preference(ToastPreferenceMessage),
    QuietPhaseChanged(QuietPhase),
}

#[derive(Debug, Clone, Copy)]
pub enum ToastPreferenceMessage {
    ToggleAlertSound,
    AlertSoundLoaded(AlertSound),
    ToggleToastArrangement,
    ToastArrangementLoaded(ToastArrangement),
}

#[derive(Debug, Clone)]
pub enum ToastActivationMessage {
    BodyClicked(u32),
    ActionClicked {
        id: u32,
        key: String,
    },
    DefaultActivated {
        id: u32,
        token: ActivationTokenOutcome,
    },
}

#[derive(Debug, Clone)]
pub enum ToastLifecycleMessage {
    CloseRequested(u32),
    CloseTagged {
        program: String,
        tag: String,
    },
    SenderLeft(String),
    HoverChanged {
        id: u32,
        pointer_presence: PointerPresence,
    },
    Dismiss(u32),
    MuteIndicator(IndicatorKey),
    TogglePanelPin(IndicatorKey),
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

impl From<ToastActivationMessage> for NotificationMessage {
    fn from(activation: ToastActivationMessage) -> Self {
        Self::Activation(activation)
    }
}

impl From<ToastLifecycleMessage> for NotificationMessage {
    fn from(lifecycle: ToastLifecycleMessage) -> Self {
        Self::Lifecycle(lifecycle)
    }
}

impl From<ServerEvent> for NotificationMessage {
    fn from(event: ServerEvent) -> Self {
        match event {
            ServerEvent::Notify(data) => Self::Served(data),
            ServerEvent::CloseRequested(id) => {
                Self::Lifecycle(ToastLifecycleMessage::CloseRequested(id))
            }
            ServerEvent::CloseTagged { program, tag } => {
                Self::Lifecycle(ToastLifecycleMessage::CloseTagged { program, tag })
            }
            ServerEvent::SenderLeft(peer_name) => {
                Self::Lifecycle(ToastLifecycleMessage::SenderLeft(peer_name))
            }
        }
    }
}
