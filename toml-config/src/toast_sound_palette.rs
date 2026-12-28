use std::{
    collections::BTreeMap,
    fmt,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    event_sounds::EventSound,
    notification_categories::{CategoryEvent, NotificationCategory},
    sound_themes::{SoundTheme, SoundThemeError, SoundThemeSearch},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum UrgencyChime {
    Critical,
    Warning,
    Question,
    Plain,
    Quiet,
}

impl fmt::Display for UrgencyChime {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            UrgencyChime::Critical => "Critical toasts",
            UrgencyChime::Warning => "Warning toasts",
            UrgencyChime::Question => "Toasts with actions",
            UrgencyChime::Plain => "Plain toasts",
            UrgencyChime::Quiet => "Quiet toasts",
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SoundVariant {
    Urgency(UrgencyChime),
    Category(NotificationCategory),
}

impl fmt::Display for SoundVariant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SoundVariant::Urgency(urgency) => write!(formatter, "{urgency}"),
            SoundVariant::Category(category) => {
                write!(formatter, "{}", CategoryEvent::from(category))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedSound {
    Silent,
    File(PathBuf),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct UrgencySounds {
    critical: PathBuf,
    warning: PathBuf,
    question: PathBuf,
    plain: PathBuf,
    quiet: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastSoundPalette {
    pub theme: SoundTheme,
    pub category_sounds: BTreeMap<NotificationCategory, ResolvedSound>,
    urgency_sounds: UrgencySounds,
}

fn urgency_chain(urgency: UrgencyChime) -> &'static [&'static str] {
    match urgency {
        UrgencyChime::Critical => &["dialog-warning", "window-attention"],
        UrgencyChime::Warning => &["dialog-warning"],
        UrgencyChime::Question => &["dialog-question", "window-question"],
        UrgencyChime::Plain => &["message"],
        UrgencyChime::Quiet => &["dialog-information"],
    }
}

fn urgency_setting(urgency: UrgencyChime) -> &'static str {
    match urgency {
        UrgencyChime::Critical => "critical toasts",
        UrgencyChime::Warning => "warning toasts",
        UrgencyChime::Question => "toasts with actions",
        UrgencyChime::Plain => "plain toasts",
        UrgencyChime::Quiet => "quiet toasts",
    }
}

fn built_in_chain(category: &NotificationCategory) -> Option<&'static [&'static str]> {
    let chain: &'static [&'static str] = match category {
        NotificationCategory::DeviceAdded => &["device-added"],
        NotificationCategory::DeviceRemoved => &["device-removed"],
        NotificationCategory::DeviceError => &["device-error", "dialog-error"],
        NotificationCategory::CallIncoming => &["phone-incoming-call"],
        NotificationCategory::CallUnanswered => &["phone-outgoing-busy"],
        NotificationCategory::CallEnded => &["phone-hangup", "service-logout"],
        NotificationCategory::EmailArrived | NotificationCategory::Email => {
            &["message-new-email", "message-new-instant"]
        }
        NotificationCategory::EmailBounced
        | NotificationCategory::InstantMessageError
        | NotificationCategory::TransferError => &["dialog-error"],
        NotificationCategory::InstantMessageReceived | NotificationCategory::InstantMessage => {
            &["message-new-instant"]
        }
        NotificationCategory::NetworkConnected => &["network-connectivity-established"],
        NotificationCategory::NetworkDisconnected => &["network-connectivity-lost"],
        NotificationCategory::NetworkError => &["network-connectivity-error", "dialog-error"],
        NotificationCategory::PresenceOnline => &["service-login"],
        NotificationCategory::PresenceOffline => &["service-logout"],
        NotificationCategory::TransferComplete => &["complete"],
        NotificationCategory::AgentApproval => &["dialog-warning-auth", "dialog-question"],
        NotificationCategory::AgentWaiting => &["message-attention", "message-new-instant"],
        NotificationCategory::AgentFinished => &["completion-success", "complete"],
        NotificationCategory::AgentFailed => &["completion-fail", "dialog-error"],
        NotificationCategory::AgentPlan => &["message-highlight", "message"],
        NotificationCategory::CiPassed => &["outcome-success", "complete"],
        NotificationCategory::CiFailed => &["outcome-failure", "dialog-error"],
        NotificationCategory::AuthFailed => &["dialog-warning-auth", "dialog-error"],
        NotificationCategory::Call
        | NotificationCategory::Device
        | NotificationCategory::Network
        | NotificationCategory::Presence
        | NotificationCategory::Transfer
        | NotificationCategory::Vendor(_)
        | NotificationCategory::Unspecified => return None,
    };
    Some(chain)
}

#[must_use]
pub fn built_in_sound_names() -> Vec<&'static str> {
    let category_chains =
        NotificationCategory::all_named().filter_map(|category| built_in_chain(&category));
    let urgency_chains = [
        UrgencyChime::Critical,
        UrgencyChime::Warning,
        UrgencyChime::Question,
        UrgencyChime::Plain,
        UrgencyChime::Quiet,
    ]
    .into_iter()
    .map(urgency_chain);
    category_chains
        .chain(urgency_chains)
        .flatten()
        .copied()
        .collect()
}

fn owned_names(chain: &[&str]) -> Vec<String> {
    chain
        .iter()
        .map(|&sound_name| sound_name.to_owned())
        .collect()
}

pub fn resolve_event_sound(
    theme: &SoundTheme,
    setting: &str,
    event_sound: &EventSound,
) -> Result<ResolvedSound, SoundThemeError> {
    match event_sound {
        EventSound::Silent => Ok(ResolvedSound::Silent),
        EventSound::Theme(sound_name) => theme
            .sound_file(sound_name)
            .map(ResolvedSound::File)
            .ok_or_else(|| SoundThemeError::SoundMissing {
                setting: setting.to_owned(),
                sound_name: sound_name.clone(),
                theme_name: theme.name.clone(),
            }),
        EventSound::File(sound_file) if sound_file.is_file() => {
            Ok(ResolvedSound::File(sound_file.clone()))
        }
        EventSound::File(sound_file) => Err(SoundThemeError::SoundFileMissing {
            setting: setting.to_owned(),
            sound_file: sound_file.clone(),
        }),
    }
}

impl ToastSoundPalette {
    pub fn resolve(
        theme_name: &str,
        category_overrides: &BTreeMap<NotificationCategory, EventSound>,
        search: &SoundThemeSearch,
    ) -> Result<Self, SoundThemeError> {
        let theme = search.theme(theme_name)?;
        let mut category_sounds = BTreeMap::new();
        for category in NotificationCategory::all_named() {
            if category_overrides.contains_key(&category) {
                continue;
            }
            let Some(chain) = built_in_chain(&category) else {
                continue;
            };
            let setting = format!("built-in sound for category {category}");
            let sound_file = theme.chain_file(&setting, &owned_names(chain))?;
            category_sounds.insert(category, ResolvedSound::File(sound_file));
        }
        for (category, event_sound) in category_overrides {
            let setting = format!("notification_toasts.category_sounds.\"{category}\"");
            category_sounds.insert(
                category.clone(),
                resolve_event_sound(&theme, &setting, event_sound)?,
            );
        }
        let urgency_file = |urgency: UrgencyChime| {
            theme.chain_file(
                urgency_setting(urgency),
                &owned_names(urgency_chain(urgency)),
            )
        };
        let urgency_sounds = UrgencySounds {
            critical: urgency_file(UrgencyChime::Critical)?,
            warning: urgency_file(UrgencyChime::Warning)?,
            question: urgency_file(UrgencyChime::Question)?,
            plain: urgency_file(UrgencyChime::Plain)?,
            quiet: urgency_file(UrgencyChime::Quiet)?,
        };
        Ok(Self {
            theme,
            category_sounds,
            urgency_sounds,
        })
    }

    #[must_use]
    pub fn urgency_file(&self, urgency: UrgencyChime) -> &Path {
        match urgency {
            UrgencyChime::Critical => &self.urgency_sounds.critical,
            UrgencyChime::Warning => &self.urgency_sounds.warning,
            UrgencyChime::Question => &self.urgency_sounds.question,
            UrgencyChime::Plain => &self.urgency_sounds.plain,
            UrgencyChime::Quiet => &self.urgency_sounds.quiet,
        }
    }
}
