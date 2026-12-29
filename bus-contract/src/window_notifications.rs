use std::{collections::HashMap, iter::once, str::FromStr};

use pulldown_cmark::{Event, Parser, html::push_html};
use serde::{Deserialize, Serialize};
use zbus::{Type, Variant};

use crate::{bus_contract::ControlCallRefusal, notification_ids::NotificationId};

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
    pub const URGENCY: &str = "urgency";
    pub const FOCUSED_WINDOW: &str = "x-sottomano-focused-window";
    pub const EXPIRE_AFTER_MILLIS: &str = "x-sottomano-expire-after-ms";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BodyFormat {
    #[default]
    Literal,
    Html,
    Markdown,
}

impl BodyFormat {
    #[must_use]
    pub fn markup(self, body_text: &str) -> String {
        let mut body_markup = String::new();
        match self {
            BodyFormat::Literal => {
                push_html(&mut body_markup, once(Event::Text(body_text.into())));
            }
            BodyFormat::Html => body_markup.push_str(body_text),
            BodyFormat::Markdown => {
                let raw_html_as_text =
                    Parser::new(body_text).map(|markdown_event| match markdown_event {
                        Event::Html(raw_html) | Event::InlineHtml(raw_html) => {
                            Event::Text(raw_html)
                        }
                        other_event => other_event,
                    });
                push_html(&mut body_markup, raw_html_as_text);
            }
        }
        body_markup
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationSeverity {
    Quiet,
    #[default]
    Normal,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowNotification {
    pub summary: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub severity: NotificationSeverity,
    pub program: String,
    #[serde(default)]
    pub actions: Vec<NotificationActionChoice>,
    #[serde(default)]
    pub focused_window: FocusedWindowPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastExpiry {
    #[default]
    SeverityDefault,
    AfterMillis(u32),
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
    pub format: BodyFormat,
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
    #[serde(default)]
    pub expiry: ToastExpiry,
}

impl NotifyRequest {
    #[must_use]
    pub fn bus_hints(&self, sender_binding: SenderBinding) -> HashMap<&'static str, Variant<'_>> {
        let urgency_hint = (
            toast_hint_names::URGENCY,
            Variant::from(match self.notification.severity {
                NotificationSeverity::Quiet => 0_u8,
                NotificationSeverity::Normal => 1_u8,
                NotificationSeverity::Critical => 2_u8,
            }),
        );
        let focused_window_hint = (
            toast_hint_names::FOCUSED_WINDOW,
            Variant::from(match self.notification.focused_window {
                FocusedWindowPolicy::Show => "show",
                FocusedWindowPolicy::Skip => "skip",
            }),
        );
        let window_hints = match &self.window {
            ToastWindowTarget::SenderWindow => Vec::new(),
            ToastWindowTarget::TitledWindow(window) => vec![
                (
                    toast_hint_names::WINDOW_APP_ID,
                    Variant::from(window.app_id.as_str()),
                ),
                (
                    toast_hint_names::WINDOW_TITLE_PART,
                    Variant::from(window.title_part.as_str()),
                ),
            ],
        };
        let tag_hint = match &self.tag {
            ToastTag::Tagged(tag) => {
                Some((toast_hint_names::STACK_TAG, Variant::from(tag.as_str())))
            }
            ToastTag::Untagged => None,
        };
        let progress_hint = match self.progress {
            ToastProgress::Percent(percent) => Some((
                toast_hint_names::PROGRESS_PERCENT,
                Variant::from(i32::from(percent.min(100))),
            )),
            ToastProgress::Unmeasured => None,
        };
        let reply_hint = match &self.reply {
            ToastReply::Offered { placeholder } => Some((
                toast_hint_names::REPLY_PLACEHOLDER,
                Variant::from(placeholder.as_str()),
            )),
            ToastReply::NotOffered => None,
        };
        let binding_hint = match sender_binding {
            SenderBinding::ClosesWithSender => {
                Some((toast_hint_names::CLOSES_WITH_SENDER, Variant::from(true)))
            }
            SenderBinding::Independent => None,
        };
        let category_hint = match &self.category {
            ToastCategory::Named(category) => {
                Some((toast_hint_names::CATEGORY, Variant::from(category.as_str())))
            }
            ToastCategory::Unspecified => None,
        };
        let sound_hint = match &self.sound {
            ToastSound::Named(sound_name) => Some((
                toast_hint_names::SOUND_NAME,
                Variant::from(sound_name.as_str()),
            )),
            ToastSound::File(sound_file) => Some((
                toast_hint_names::SOUND_FILE,
                Variant::from(sound_file.as_str()),
            )),
            ToastSound::Suppressed => Some((toast_hint_names::SUPPRESS_SOUND, Variant::from(true))),
            ToastSound::ThemeDefault => None,
        };
        let expiry_hint = match self.expiry {
            ToastExpiry::AfterMillis(millis) => {
                Some((toast_hint_names::EXPIRE_AFTER_MILLIS, Variant::from(millis)))
            }
            ToastExpiry::SeverityDefault => None,
        };
        window_hints
            .into_iter()
            .chain([urgency_hint, focused_window_hint])
            .chain(tag_hint)
            .chain(progress_hint)
            .chain(reply_hint)
            .chain(binding_hint)
            .chain(category_hint)
            .chain(sound_hint)
            .chain(expiry_hint)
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
    interface = "work.sottomano.WindowNotifications1",
    default_service = "work.sottomano",
    default_path = "/work/sottomano/WindowNotifications"
)]
pub trait WindowNotifications1 {
    fn notify(
        &self,
        program: &str,
        summary: &str,
        body: &str,
        actions: &[NotificationActionChoice],
        hints: HashMap<&str, Variant<'_>>,
    ) -> Result<NotificationId, ControlCallRefusal>;

    fn close_tagged(&self, program: &str, tag: &str) -> Result<(), ControlCallRefusal>;
}

#[cfg(test)]
mod tests {
    use super::{
        BodyFormat, FocusedWindowPolicy, NotificationSeverity, NotifyRequest, SenderBinding,
        TitledWindow, ToastExpiry, ToastWindowTarget, toast_hint_names,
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
        assert!(request.notification.body.is_empty());
        assert_eq!(request.format, BodyFormat::Literal);
    }

    #[test]
    fn a_full_request_names_its_window_body_and_actions() {
        let request: NotifyRequest = serde_json::from_str(
            r#"{
                "summary": "Cursor finished in sottomano",
                "program": "cursor",
                "severity": "critical",
                "focused_window": "skip",
                "body": "**Done.**",
                "format": "markdown",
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
        assert_eq!(request.format, BodyFormat::Markdown);
        assert_eq!(request.notification.actions[0].key, "move");
        assert_eq!(
            request.notification.focused_window,
            FocusedWindowPolicy::Skip
        );
    }

    #[test]
    fn a_requested_expiry_travels_as_a_millisecond_hint() {
        let request: NotifyRequest = serde_json::from_str(
            r#"{"summary": "Bash failed", "program": "claude", "expiry": {"after-millis": 5000}}"#,
        )
        .unwrap();
        assert_eq!(request.expiry, ToastExpiry::AfterMillis(5000));
        let hints = request.bus_hints(SenderBinding::Independent);
        assert_eq!(
            hints
                .get(toast_hint_names::EXPIRE_AFTER_MILLIS)
                .and_then(|millis| u32::try_from(millis).ok()),
            Some(5000)
        );
    }

    #[test]
    fn a_request_without_expiry_sends_no_expiry_hint() {
        let request: NotifyRequest =
            serde_json::from_str(r#"{"summary": "Turn complete", "program": "maki"}"#).unwrap();
        assert_eq!(request.expiry, ToastExpiry::SeverityDefault);
        assert!(
            !request
                .bus_hints(SenderBinding::Independent)
                .contains_key(toast_hint_names::EXPIRE_AFTER_MILLIS)
        );
    }

    #[test]
    fn literal_bodies_are_escaped() {
        assert_eq!(
            BodyFormat::Literal.markup("cargo test <all> & more"),
            "cargo test &lt;all&gt; &amp; more"
        );
    }

    #[test]
    fn html_bodies_pass_unchanged() {
        assert_eq!(BodyFormat::Html.markup("<b>done</b>"), "<b>done</b>");
    }

    #[test]
    fn markdown_bodies_render_as_html_with_raw_html_shown_as_text() {
        assert_eq!(
            BodyFormat::Markdown.markup("**nobody** adds `services.bootvine` <now>"),
            "<p><strong>nobody</strong> adds <code>services.bootvine</code> &lt;now&gt;</p>\n"
        );
    }
}
