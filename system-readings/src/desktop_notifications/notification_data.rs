use std::{
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use sottomano_app_integration::shell_integration::shell_reports::ShellIntegrationEvent;
use sottomano_bus_contract::browser_page_reports::BrowserWindowId;
pub use sottomano_bus_contract::{
    notification_ids::{CloseReason, NotANotificationId, NotificationId},
    window_notifications::FocusedWindowPolicy,
};
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_system_ids::ProcessId;
use sottomano_toml_config::{notification_categories::NotificationCategory, severity::Severity};
use uom::si::f64::Ratio;

use crate::{
    desktop_notifications::{
        appearance_requests::{AppearanceRequest, AppearanceStatusPublisher},
        notification_image_policy::ImageRole,
        quiet_requests::{QuietRequest, QuietStatusPublisher},
        spec_hints::{Persistence, SoundRequest, SpecAppIcon, SpecImage},
        vendor_hints::StackTag,
    },
    login_session_presence::sender_login_origin::SenderLoginOrigin,
    system_protocol_clients::dbus_desktop_buses::OwnerProcess,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExpireTimeout {
    Never,
    After(Duration),
    #[default]
    ServerDefault,
}

impl ExpireTimeout {
    #[must_use]
    pub fn client_requested_millis(requested: i32) -> Self {
        match u64::try_from(requested) {
            Ok(0) => Self::Never,
            Ok(millis) => Self::After(Duration::from_millis(millis)),
            Err(_) => Self::ServerDefault,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionButtonTone {
    Plain,
    Affirmative,
    Cautious,
    Destructive,
}

#[must_use]
pub fn action_key_tone(action_key: &str) -> ActionButtonTone {
    match action_key {
        "quit" | "deny" | "end" | "reject" => ActionButtonTone::Destructive,
        "stop" | "cancel" | "later" | "snooze" => ActionButtonTone::Cautious,
        _ => ActionButtonTone::Affirmative,
    }
}

#[derive(Debug, Clone)]
pub struct NotifAction {
    pub key: String,
    pub label: String,
    pub tone: ActionButtonTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Residency {
    #[default]
    Transient,
    Resident,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum NotifyingAppName {
    Named(String),
    #[default]
    Unnamed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum NotificationBody {
    #[default]
    Bodiless,
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum NotificationProgress {
    #[default]
    Unmeasured,
    Measured(Ratio),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SenderWindowHint {
    Window(WindowId),
    TerminalShell(ProcessId),
    TitledWindow {
        app_id: String,
        title_part: String,
    },
    BrowserWindow(BrowserWindowId),
    #[default]
    Unhinted,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SenderBusBinding {
    #[default]
    Unbound,
    ClosesWithSender(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DesktopEntryHint {
    Entry(String),
    #[default]
    Unhinted,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum CompositorWindowText {
    #[default]
    Unsent,
    Sent(String),
}

#[derive(Debug, Clone, Default)]
pub struct NotificationData {
    pub app_name: NotifyingAppName,
    pub app_icon: SpecAppIcon,
    pub summary: String,
    pub body: NotificationBody,
    pub actions: Vec<NotifAction>,
    pub severity: Severity,
    pub expire_timeout: ExpireTimeout,
    pub window_id_hint: SenderWindowHint,
    pub compositor_window_text: CompositorWindowText,
    pub focused_window: FocusedWindowPolicy,
    pub sender: OwnerProcess,
    pub sender_login: SenderLoginOrigin,
    pub sender_binding: SenderBusBinding,
    pub sender_ancestry: Vec<ProcessId>,
    pub desktop_entry: DesktopEntryHint,
    pub image: SpecImage,
    pub image_role: ImageRole,
    pub sound_request: SoundRequest,
    pub category: NotificationCategory,
    pub residency: Residency,
    pub persistence: Persistence,
    pub stack_tag: StackTag,
    pub progress: NotificationProgress,
    pub reply: ReplyPrompt,
}

impl NotificationData {
    pub fn shell_notification(summary: impl Into<String>) -> Self {
        Self {
            app_name: NotifyingAppName::Named("sottomano".to_owned()),
            summary: summary.into(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ReplyPrompt {
    Offered {
        placeholder: String,
        submit: String,
    },
    #[default]
    NotOffered,
}

#[derive(Debug)]
pub enum ServerEvent {
    Notify {
        id: NotificationId,
        data: Box<NotificationData>,
    },
    CloseRequested(NotificationId),
    CloseTagged {
        program: String,
        tag: String,
    },
}

#[derive(Debug)]
pub enum ServedBusEvent {
    Notification(ServerEvent),
    Shell(ShellIntegrationEvent),
    Quiet(QuietRequest),
    QuietStatusPublisherReady(QuietStatusPublisher),
    Appearance(AppearanceRequest),
    AppearanceStatusPublisherReady(AppearanceStatusPublisher),
    BrowserPageReportsServed,
    PeerLeft(String),
}

#[derive(Debug, Clone)]
pub enum Outbound {
    ActivationToken {
        id: NotificationId,
        token: String,
    },
    ActionInvoked {
        id: NotificationId,
        key: String,
    },
    Replied {
        id: NotificationId,
        text: String,
    },
    Closed {
        id: NotificationId,
        reason: CloseReason,
    },
}

#[derive(Debug)]
pub(crate) struct IssuedNotificationIds {
    next_issued: AtomicU32,
}

impl Default for IssuedNotificationIds {
    fn default() -> Self {
        Self {
            next_issued: AtomicU32::new(u32::from(NotificationId::first())),
        }
    }
}

impl IssuedNotificationIds {
    pub(crate) fn issue(&self) -> NotificationId {
        match NotificationId::try_from(self.next_issued.fetch_add(1, Ordering::Relaxed)) {
            Ok(issued) => issued,
            Err(NotANotificationId) => self.issue(),
        }
    }

    pub(crate) fn replaced_or_fresh(&self, replacement: NotificationReplacement) -> NotificationId {
        match replacement {
            NotificationReplacement::Replacing(replaced)
                if u32::from(replaced) < self.next_issued.load(Ordering::Relaxed) =>
            {
                replaced
            }
            NotificationReplacement::Replacing(_) | NotificationReplacement::Fresh => self.issue(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotificationReplacement {
    Fresh,
    Replacing(NotificationId),
}

impl From<u32> for NotificationReplacement {
    fn from(replaces_id: u32) -> Self {
        match NotificationId::try_from(replaces_id) {
            Ok(replaced) => NotificationReplacement::Replacing(replaced),
            Err(NotANotificationId) => NotificationReplacement::Fresh,
        }
    }
}
