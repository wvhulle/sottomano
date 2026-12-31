use std::{collections::HashMap, iter::once, str::FromStr};

use pulldown_cmark::{Event, Parser, html::push_html};
use serde::{Deserialize, Serialize};
use zbus::{Type, Variant};

use self::action_meanings::{ActionMeaning, ActionMeaningSource};
use crate::{
    browser_page_reports::BrowserWindowId, bus_contract::ControlCallRefusal,
    notification_ids::NotificationId,
};

pub mod action_meanings;

pub mod toast_hint_names {
    pub const ACTION_MEANINGS: &str = "x-sottomano-action-meanings";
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
    pub const BROWSER_WINDOW: &str = "x-sottomano-browser-window";
    pub const REPLACES_TOAST: &str = "x-sottomano-replaces-toast";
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationActionChoice {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub meaning: ActionMeaningSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct KeyedActionLabel {
    pub key: String,
    pub label: String,
}

impl From<&NotificationActionChoice> for KeyedActionLabel {
    fn from(choice: &NotificationActionChoice) -> Self {
        Self {
            key: choice.key.clone(),
            label: choice.label.clone(),
        }
    }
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
    BrowserWindow(BrowserWindowId),
}

impl ToastWindowTarget {
    fn bus_hints(&self) -> HashMap<&'static str, Variant<'_>> {
        match self {
            ToastWindowTarget::SenderWindow => HashMap::new(),
            ToastWindowTarget::TitledWindow(window) => HashMap::from([
                (
                    toast_hint_names::WINDOW_APP_ID,
                    Variant::from(window.app_id.as_str()),
                ),
                (
                    toast_hint_names::WINDOW_TITLE_PART,
                    Variant::from(window.title_part.as_str()),
                ),
            ]),
            ToastWindowTarget::BrowserWindow(browser_window) => HashMap::from([(
                toast_hint_names::BROWSER_WINDOW,
                Variant::from(i32::from(*browser_window)),
            )]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToastReplacement {
    #[default]
    Fresh,
    Replacing(NotificationId),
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
    #[serde(default)]
    pub replacement: ToastReplacement,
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
        let replacement_hint = match self.replacement {
            ToastReplacement::Replacing(replaced_toast) => Some((
                toast_hint_names::REPLACES_TOAST,
                Variant::from(u32::from(replaced_toast)),
            )),
            ToastReplacement::Fresh => None,
        };
        let stated_meanings: HashMap<&str, ActionMeaning> = self
            .notification
            .actions
            .iter()
            .filter_map(|choice| match choice.meaning {
                ActionMeaningSource::Stated(meaning) => Some((choice.key.as_str(), meaning)),
                ActionMeaningSource::Inferred => None,
            })
            .collect();
        let meanings_hint = if stated_meanings.is_empty() {
            None
        } else {
            Some((
                toast_hint_names::ACTION_MEANINGS,
                Variant::from(
                    serde_json::to_string(&stated_meanings)
                        .expect("a map from text to unit variants is always valid JSON"),
                ),
            ))
        };
        self.window
            .bus_hints()
            .into_iter()
            .chain([urgency_hint, focused_window_hint])
            .chain(tag_hint)
            .chain(progress_hint)
            .chain(reply_hint)
            .chain(binding_hint)
            .chain(category_hint)
            .chain(sound_hint)
            .chain(expiry_hint)
            .chain(replacement_hint)
            .chain(meanings_hint)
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
        actions: &[KeyedActionLabel],
        hints: HashMap<&str, Variant<'_>>,
    ) -> Result<NotificationId, ControlCallRefusal>;

    fn close_tagged(&self, program: &str, tag: &str) -> Result<(), ControlCallRefusal>;
}

#[cfg(test)]
mod notify_request_tests;
