use std::path::PathBuf;

use sottomano_system_readings::desktop_notifications::{
    notification_data::NotificationData, spec_categories::NotificationCategory,
    spec_hints::SoundRequest,
};
use sottomano_toml_config::severity::Severity;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundChoice {
    Silent,
    RequestedFile(PathBuf),
    RequestedThemeSound(String),
    PolicyThemeSounds(&'static [&'static str]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastSlot {
    Vacant,
    Occupied { shown_severity: Severity },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CategorySounds {
    Chain(&'static [&'static str]),
    Unmapped,
}

fn category_sounds(category: &NotificationCategory) -> CategorySounds {
    match category {
        NotificationCategory::DeviceAdded => CategorySounds::Chain(&["device-added"]),
        NotificationCategory::DeviceRemoved => CategorySounds::Chain(&["device-removed"]),
        NotificationCategory::DeviceError => {
            CategorySounds::Chain(&["device-error", "dialog-error"])
        }
        NotificationCategory::CallIncoming => CategorySounds::Chain(&["phone-incoming-call"]),
        NotificationCategory::CallUnanswered => CategorySounds::Chain(&["phone-outgoing-busy"]),
        NotificationCategory::CallEnded => {
            CategorySounds::Chain(&["phone-hangup", "service-logout"])
        }
        NotificationCategory::EmailArrived | NotificationCategory::Email => {
            CategorySounds::Chain(&["message-new-email", "message-new-instant"])
        }
        NotificationCategory::EmailBounced
        | NotificationCategory::InstantMessageError
        | NotificationCategory::TransferError => CategorySounds::Chain(&["dialog-error"]),
        NotificationCategory::InstantMessageReceived | NotificationCategory::InstantMessage => {
            CategorySounds::Chain(&["message-new-instant"])
        }
        NotificationCategory::NetworkConnected => {
            CategorySounds::Chain(&["network-connectivity-established"])
        }
        NotificationCategory::NetworkDisconnected => {
            CategorySounds::Chain(&["network-connectivity-lost"])
        }
        NotificationCategory::NetworkError => {
            CategorySounds::Chain(&["network-connectivity-error", "dialog-error"])
        }
        NotificationCategory::PresenceOnline => CategorySounds::Chain(&["service-login"]),
        NotificationCategory::PresenceOffline => CategorySounds::Chain(&["service-logout"]),
        NotificationCategory::TransferComplete => CategorySounds::Chain(&["complete"]),
        NotificationCategory::Call
        | NotificationCategory::Device
        | NotificationCategory::Network
        | NotificationCategory::Presence
        | NotificationCategory::Transfer
        | NotificationCategory::Vendor(_)
        | NotificationCategory::Unspecified => CategorySounds::Unmapped,
    }
}

fn urgency_sounds(data: &NotificationData) -> &'static [&'static str] {
    match data.severity {
        Severity::Critical => &["dialog-warning", "window-attention"],
        Severity::Warning => &["dialog-warning"],
        Severity::Normal if !data.actions.is_empty() => &["window-question"],
        Severity::Normal | Severity::Good => &["message"],
        Severity::Quiet => &["dialog-information"],
    }
}

#[must_use]
pub fn sound_choice(data: &NotificationData, toast_slot: ToastSlot) -> SoundChoice {
    if let ToastSlot::Occupied { shown_severity } = toast_slot
        && data.severity <= shown_severity
    {
        return SoundChoice::Silent;
    }
    match &data.sound_request {
        SoundRequest::Suppressed => return SoundChoice::Silent,
        SoundRequest::File(sound_file) => return SoundChoice::RequestedFile(sound_file.clone()),
        SoundRequest::ThemeName(sound_name) => {
            return SoundChoice::RequestedThemeSound(sound_name.clone());
        }
        SoundRequest::Unspecified => {}
    }
    match category_sounds(&data.category) {
        CategorySounds::Chain(sound_names) => SoundChoice::PolicyThemeSounds(sound_names),
        CategorySounds::Unmapped => SoundChoice::PolicyThemeSounds(urgency_sounds(data)),
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    fn notification(category: &str, severity: Severity) -> NotificationData {
        NotificationData {
            category: NotificationCategory::from(category),
            severity,
            ..NotificationData::default()
        }
    }

    #[test]
    fn refreshing_a_shown_toast_at_the_same_severity_is_silent() {
        let ram_refresh = notification("x-app", Severity::Critical);
        assert_eq!(
            sound_choice(
                &ram_refresh,
                ToastSlot::Occupied {
                    shown_severity: Severity::Critical
                }
            ),
            SoundChoice::Silent
        );
    }

    #[test]
    fn escalating_a_shown_toast_chimes() {
        let escalated_refresh = notification("x-app", Severity::Critical);
        assert_eq!(
            sound_choice(
                &escalated_refresh,
                ToastSlot::Occupied {
                    shown_severity: Severity::Warning
                }
            ),
            SoundChoice::PolicyThemeSounds(&["dialog-warning", "window-attention"])
        );
    }
}
