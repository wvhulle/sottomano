pub mod media_lyrics;

use serde::{Deserialize, Serialize};

use self::media_lyrics::MediaLyricsConfig;
use crate::{percentage::Percentage, severity::SeverityLimits};

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaMenuConfig {
    pub player: PlayerGroupConfig,
    pub audio: AudioGroupConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlayerGroupConfig {
    pub lyrics: MediaLyricsConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioGroupConfig {
    pub speaker_level: SeverityLimits<Percentage>,
    pub microphone_level: SeverityLimits<Percentage>,
}

impl Default for AudioGroupConfig {
    fn default() -> Self {
        Self {
            speaker_level: SeverityLimits {
                warning: Percentage::known(80),
                critical: Percentage::known(95),
            },
            microphone_level: SeverityLimits {
                warning: Percentage::known(50),
                critical: Percentage::known(15),
            },
        }
    }
}
