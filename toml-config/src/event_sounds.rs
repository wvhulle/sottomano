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

#[derive(Debug, Clone, Copy)]
pub struct NamedEventSound<'sounds> {
    pub key: &'static str,
    pub sound: &'sounds EventSound,
}

impl PresenceSounds {
    #[must_use]
    pub fn named_sounds(&self) -> [NamedEventSound<'_>; 2] {
        [
            NamedEventSound {
                key: "appeared",
                sound: &self.appeared,
            },
            NamedEventSound {
                key: "disappeared",
                sound: &self.disappeared,
            },
        ]
    }
}

impl PowerSounds {
    #[must_use]
    pub fn named_sounds(&self) -> [NamedEventSound<'_>; 4] {
        [
            NamedEventSound {
                key: "plugged",
                sound: &self.plugged,
            },
            NamedEventSound {
                key: "unplugged",
                sound: &self.unplugged,
            },
            NamedEventSound {
                key: "low",
                sound: &self.low,
            },
            NamedEventSound {
                key: "critical",
                sound: &self.critical,
            },
        ]
    }
}
