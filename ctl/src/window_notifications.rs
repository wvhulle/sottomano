use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[zvariant(signature = "s")]
#[serde(rename_all = "kebab-case")]
pub enum SectionStyle {
    Text,
    Code,
    Quote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct NotificationSection {
    pub style: SectionStyle,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[zvariant(signature = "s")]
#[serde(rename_all = "kebab-case")]
pub enum NotificationSeverity {
    Quiet,
    #[default]
    Normal,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Type)]
#[zvariant(signature = "s")]
#[serde(rename_all = "kebab-case")]
pub enum FocusedWindowPolicy {
    #[default]
    Show,
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct NotificationActionChoice {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct WindowNotification {
    pub summary: String,
    #[serde(default)]
    pub sections: Vec<NotificationSection>,
    #[serde(default)]
    pub severity: NotificationSeverity,
    pub program: String,
    #[serde(default)]
    pub actions: Vec<NotificationActionChoice>,
    #[serde(default)]
    pub focused_window: FocusedWindowPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct TitledWindow {
    pub app_id: String,
    pub title_part: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowLocator {
    #[default]
    CallerAncestry,
    TitledWindow(TitledWindow),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifyRequest {
    #[serde(flatten)]
    pub notification: WindowNotification,
    #[serde(default)]
    pub window: WindowLocator,
}

#[zbus::proxy(
    interface = "work.sottomano.Notify1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/Notify1"
)]
pub trait WindowNotifier {
    fn notify(&self, notification: WindowNotification) -> zbus::Result<u32>;

    fn notify_titled_window(
        &self,
        notification: WindowNotification,
        window: TitledWindow,
    ) -> zbus::Result<u32>;
}
