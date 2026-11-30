pub mod media_lyrics;

use serde::{Deserialize, Serialize};

use self::media_lyrics::MediaLyricsConfig;
use crate::event_sounds::DictationSounds;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaMenuConfig {
    pub media: MediaGroupConfig,
    pub voice_dictation: VoiceDictationGroupConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct VoiceDictationGroupConfig {
    pub sounds: DictationSounds,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct MediaGroupConfig {
    pub lyrics: MediaLyricsConfig,
}
