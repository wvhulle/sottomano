use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum EventSound {
    Silent,
    Theme(String),
    File(PathBuf),
}

impl EventSound {
    #[must_use]
    pub fn theme(sound_name: &str) -> Self {
        EventSound::Theme(sound_name.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PresenceSounds {
    pub appeared: EventSound,
    pub disappeared: EventSound,
}

impl Default for PresenceSounds {
    fn default() -> Self {
        Self {
            appeared: EventSound::theme("device-added"),
            disappeared: EventSound::theme("device-removed"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PowerSounds {
    pub plugged: EventSound,
    pub unplugged: EventSound,
    pub low: EventSound,
    pub critical: EventSound,
}

impl Default for PowerSounds {
    fn default() -> Self {
        Self {
            plugged: EventSound::theme("power-plug"),
            unplugged: EventSound::theme("power-unplug"),
            low: EventSound::theme("battery-low"),
            critical: EventSound::theme("battery-caution"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct DictationSounds {
    pub listening: EventSound,
    pub finished: EventSound,
    pub failed: EventSound,
}

impl Default for DictationSounds {
    fn default() -> Self {
        Self {
            listening: EventSound::theme("service-login"),
            finished: EventSound::theme("service-logout"),
            failed: EventSound::theme("dialog-error"),
        }
    }
}

impl PresenceSounds {
    #[must_use]
    pub fn named_sounds(&self) -> [(&'static str, &EventSound); 2] {
        [
            ("appeared", &self.appeared),
            ("disappeared", &self.disappeared),
        ]
    }
}

impl PowerSounds {
    #[must_use]
    pub fn named_sounds(&self) -> [(&'static str, &EventSound); 4] {
        [
            ("plugged", &self.plugged),
            ("unplugged", &self.unplugged),
            ("low", &self.low),
            ("critical", &self.critical),
        ]
    }
}

impl DictationSounds {
    #[must_use]
    pub fn named_sounds(&self) -> [(&'static str, &EventSound); 3] {
        [
            ("listening", &self.listening),
            ("finished", &self.finished),
            ("failed", &self.failed),
        ]
    }
}
