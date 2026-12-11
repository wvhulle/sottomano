use std::str::FromStr;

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
pub enum ToastWindowTarget {
    #[default]
    SenderWindow,
    TitledWindow(TitledWindow),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifyRequest {
    #[serde(flatten)]
    pub notification: WindowNotification,
    #[serde(default)]
    pub window: ToastWindowTarget,
}

impl FromStr for NotifyRequest {
    type Err = serde_json::Error;

    fn from_str(request_text: &str) -> Result<Self, Self::Err> {
        serde_json::from_str(request_text)
    }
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

#[cfg(test)]
mod tests {
    use super::{
        FocusedWindowPolicy, NotificationSeverity, NotifyRequest, SectionStyle, TitledWindow,
        ToastWindowTarget,
    };

    #[test]
    fn a_minimal_request_shows_a_normal_toast_at_the_sender_window() {
        let request: NotifyRequest =
            serde_json::from_str(r#"{"summary": "Turn complete", "program": "maki"}"#).unwrap();
        assert_eq!(request.window, ToastWindowTarget::SenderWindow);
        assert_eq!(request.notification.severity, NotificationSeverity::Normal);
        assert_eq!(
            request.notification.focused_window,
            FocusedWindowPolicy::Show
        );
        assert!(request.notification.sections.is_empty());
    }

    #[test]
    fn a_full_request_names_its_window_sections_and_actions() {
        let request: NotifyRequest = serde_json::from_str(
            r#"{
                "summary": "Cursor finished in sottomano",
                "program": "cursor",
                "severity": "critical",
                "focused_window": "skip",
                "sections": [{"style": "quote", "text": "Done."}],
                "actions": [{"key": "move", "label": "Move here"}],
                "window": {"titled-window": {"app_id": "cursor", "title_part": "sottomano"}}
            }"#,
        )
        .unwrap();
        assert_eq!(
            request.window,
            ToastWindowTarget::TitledWindow(TitledWindow {
                app_id: "cursor".to_owned(),
                title_part: "sottomano".to_owned(),
            })
        );
        assert_eq!(request.notification.sections[0].style, SectionStyle::Quote);
        assert_eq!(request.notification.actions[0].key, "move");
        assert_eq!(
            request.notification.focused_window,
            FocusedWindowPolicy::Skip
        );
    }
}
