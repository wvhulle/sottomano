use std::time::Duration;

use sottomano_app_integration::terminal::shell_reports::ShellIntegrationEvent;
use sottomano_compositor_model::compositor_ids::WindowId;
use sottomano_ctl::system_ids::ProcessId;
pub use sottomano_ctl::window_notifications::FocusedWindowPolicy;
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

#[must_use]
pub fn action_key_severity(action_key: &str) -> Severity {
    match action_key {
        "quit" | "deny" | "end" | "reject" => Severity::Critical,
        "stop" | "cancel" | "later" | "snooze" => Severity::Warning,
        _ => Severity::Good,
    }
}

#[derive(Debug, Clone)]
pub struct NotifAction {
    pub key: String,
    pub label: String,
    pub severity: Severity,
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
    pub id: u32,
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
    pub fn shell_notification(id: u32, summary: impl Into<String>) -> Self {
        Self {
            id,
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
    Notify(Box<NotificationData>),
    CloseRequested(u32),
    CloseTagged { program: String, tag: String },
}

#[derive(Debug)]
pub enum ServedBusEvent {
    Notification(ServerEvent),
    Shell(ShellIntegrationEvent),
    Quiet(QuietRequest),
    QuietStatusPublisherReady(QuietStatusPublisher),
    Appearance(AppearanceRequest),
    AppearanceStatusPublisherReady(AppearanceStatusPublisher),
    PeerLeft(String),
}

pub mod close_reason {
    pub const EXPIRED: u32 = 1;
    pub const DISMISSED: u32 = 2;
    pub const CLOSED_BY_CALL: u32 = 3;
    pub const UNDEFINED: u32 = 4;
}

#[derive(Debug, Clone)]
pub enum Outbound {
    ActivationToken { id: u32, token: String },
    ActionInvoked { id: u32, key: String },
    Replied { id: u32, text: String },
    Closed { id: u32, reason: u32 },
}
