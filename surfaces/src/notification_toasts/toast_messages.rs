use iced::Rectangle;
use sottomano_system_commands::desktop_notifications::alert_sound_policy::SoundChoice;
use sottomano_system_readings::desktop_notifications::{
    freedesktop_notification_server::NotificationSignals,
    notification_data::{NotificationData, NotificationId, ServerEvent},
};

use crate::{
    background_runtime::layer_surfaces::ActivationTokenOutcome,
    hover_cards::PointerPresence,
    node_paths::IndicatorPath,
    notification_toasts::{
        toast_identity::ToastId,
        toast_preferences::{AlertSound, QuietPhase, ToastArrangement},
    },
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
    Served {
        id: NotificationId,
        data: Box<NotificationData>,
    },
    Activation(ToastActivationMessage),
    Lifecycle(ToastLifecycleMessage),
    Preference(ToastPreferenceMessage),
    QuietPhaseChanged(QuietPhase),
    PreviewSound(SoundChoice),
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
    BodyClicked(ToastId),
    ActionClicked {
        id: ToastId,
        key: String,
    },
    DefaultActivated {
        id: ToastId,
        token: ActivationTokenOutcome,
    },
}

#[derive(Debug, Clone)]
pub enum ToastLifecycleMessage {
    CloseRequested(ToastId),
    CloseTagged {
        program: String,
        tag: String,
    },
    SenderLeft(String),
    HoverChanged {
        id: ToastId,
        pointer_presence: PointerPresence,
    },
    Dismiss(ToastId),
    MuteIndicator(IndicatorPath),
    TogglePanelPin(IndicatorPath),
    Reply {
        id: ToastId,
        message: ReplyMessage,
    },
    OpenFile(ToastId),
    CopyFilePath(ToastId),
    ExpiryDue,
    CardsLaidOut {
        output: String,
        toast_cards: Vec<Rectangle>,
    },
    CardAppeared(ToastId),
    CardCollapsed(ToastId),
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
            ServerEvent::Notify { id, data } => Self::Served { id, data },
            ServerEvent::CloseRequested(id) => {
                Self::Lifecycle(ToastLifecycleMessage::CloseRequested(ToastId::Bus(id)))
            }
            ServerEvent::CloseTagged { program, tag } => {
                Self::Lifecycle(ToastLifecycleMessage::CloseTagged { program, tag })
            }
        }
    }
}
