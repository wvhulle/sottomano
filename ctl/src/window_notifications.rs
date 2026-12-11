use std::{collections::HashMap, str::FromStr};

use serde::{Deserialize, Serialize};
use zbus::zvariant::{Type, Value};

pub mod toast_hint_names {
    pub const STACK_TAG: &str = "x-dunst-stack-tag";
    pub const PROGRESS_PERCENT: &str = "value";
    pub const REPLY_PLACEHOLDER: &str = "x-kde-reply-placeholder-text";
    pub const WINDOW_APP_ID: &str = "x-sottomano-window-app-id";
    pub const WINDOW_TITLE_PART: &str = "x-sottomano-window-title-part";
    pub const CLOSES_WITH_SENDER: &str = "x-sottomano-closes-with-sender";
    pub const CATEGORY: &str = "category";
    pub const SOUND_NAME: &str = "sound-name";
    pub const SOUND_FILE: &str = "sound-file";
    pub const SUPPRESS_SOUND: &str = "suppress-sound";
}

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

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastTag {
    #[default]
    Untagged,
    Tagged(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastProgress {
    #[default]
    Unmeasured,
    Percent(u8),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastReply {
    #[default]
    NotOffered,
    Offered {
        placeholder: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastCategory {
    #[default]
    Unspecified,
    Named(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastSound {
    #[default]
    ThemeDefault,
    Named(String),
    File(String),
    Suppressed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SenderBinding {
    #[default]
    Independent,
    ClosesWithSender,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotifyRequest {
    #[serde(flatten)]
    pub notification: WindowNotification,
    #[serde(default)]
    pub window: ToastWindowTarget,
    #[serde(default)]
    pub tag: ToastTag,
    #[serde(default)]
    pub progress: ToastProgress,
    #[serde(default)]
    pub reply: ToastReply,
    #[serde(default)]
    pub category: ToastCategory,
    #[serde(default)]
    pub sound: ToastSound,
}

impl NotifyRequest {
    #[must_use]
    pub fn bus_hints(&self, sender_binding: SenderBinding) -> HashMap<&'static str, Value<'_>> {
        let window_hints = match &self.window {
            ToastWindowTarget::SenderWindow => Vec::new(),
            ToastWindowTarget::TitledWindow(window) => vec![
                (
                    toast_hint_names::WINDOW_APP_ID,
                    Value::from(window.app_id.as_str()),
                ),
                (
                    toast_hint_names::WINDOW_TITLE_PART,
                    Value::from(window.title_part.as_str()),
                ),
            ],
        };
        let tag_hint = match &self.tag {
            ToastTag::Tagged(tag) => Some((toast_hint_names::STACK_TAG, Value::from(tag.as_str()))),
            ToastTag::Untagged => None,
        };
        let progress_hint = match self.progress {
            ToastProgress::Percent(percent) => Some((
                toast_hint_names::PROGRESS_PERCENT,
                Value::from(i32::from(percent.min(100))),
            )),
            ToastProgress::Unmeasured => None,
        };
        let reply_hint = match &self.reply {
            ToastReply::Offered { placeholder } => Some((
                toast_hint_names::REPLY_PLACEHOLDER,
                Value::from(placeholder.as_str()),
            )),
            ToastReply::NotOffered => None,
        };
        let binding_hint = match sender_binding {
            SenderBinding::ClosesWithSender => {
                Some((toast_hint_names::CLOSES_WITH_SENDER, Value::from(true)))
            }
            SenderBinding::Independent => None,
        };
        let category_hint = match &self.category {
            ToastCategory::Named(category) => {
                Some((toast_hint_names::CATEGORY, Value::from(category.as_str())))
            }
            ToastCategory::Unspecified => None,
        };
        let sound_hint = match &self.sound {
            ToastSound::Named(sound_name) => Some((
                toast_hint_names::SOUND_NAME,
                Value::from(sound_name.as_str()),
            )),
            ToastSound::File(sound_file) => Some((
                toast_hint_names::SOUND_FILE,
                Value::from(sound_file.as_str()),
            )),
            ToastSound::Suppressed => Some((toast_hint_names::SUPPRESS_SOUND, Value::from(true))),
            ToastSound::ThemeDefault => None,
        };
        window_hints
            .into_iter()
            .chain(tag_hint)
            .chain(progress_hint)
            .chain(reply_hint)
            .chain(binding_hint)
            .chain(category_hint)
            .chain(sound_hint)
            .collect()
    }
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

    fn notify_with_hints(
        &self,
        notification: WindowNotification,
        hints: HashMap<&str, Value<'_>>,
    ) -> zbus::Result<u32>;

    fn close_tagged(&self, program: &str, tag: &str) -> zbus::Result<()>;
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
