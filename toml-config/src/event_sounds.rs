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

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::EventSound;

    #[derive(Debug, Deserialize)]
    struct SoundTable {
        appeared: EventSound,
    }

    fn parsed(source: &str) -> EventSound {
        toml::from_str::<SoundTable>(source).unwrap().appeared
    }

    #[test]
    fn each_sound_form_reads_from_toml() {
        assert_eq!(parsed(r#"appeared = "silent""#), EventSound::Silent);
        assert_eq!(
            parsed(r#"appeared = { theme = "device-added" }"#),
            EventSound::theme("device-added")
        );
        assert_eq!(
            parsed(r#"appeared = { file = "/tmp/plug.oga" }"#),
            EventSound::File("/tmp/plug.oga".into())
        );
    }
}
