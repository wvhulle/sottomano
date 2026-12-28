use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        audio_indicators::AudioIndicatorKey, capture_indicators::CapturingAppKey,
        child_identity::ChildIdentity, player_indicators::PlayerIndicatorKey,
        voice_dictation_indicators::VoiceDictationIndicatorKey,
    },
    menu_handles::menu_group_keys::{MediaGroupKey, PlayerKey},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaIndicatorPath {
    Player(PlayerKey, PlayerIndicatorKey),
    Audio(AudioIndicatorKey),
    Capture(CapturingAppKey),
    VoiceDictation(VoiceDictationIndicatorKey),
}

impl From<&MediaIndicatorPath> for MediaGroupKey {
    fn from(path: &MediaIndicatorPath) -> Self {
        match path {
            MediaIndicatorPath::Player(player, _) => MediaGroupKey::Player(player.clone()),
            MediaIndicatorPath::Audio(_) => MediaGroupKey::Audio,
            MediaIndicatorPath::Capture(_) => MediaGroupKey::Capture,
            MediaIndicatorPath::VoiceDictation(_) => MediaGroupKey::VoiceDictation,
        }
    }
}

impl<'path> From<&'path MediaIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path MediaIndicatorPath) -> Self {
        match path {
            MediaIndicatorPath::Player(_, child) => child,
            MediaIndicatorPath::Audio(child) => child,
            MediaIndicatorPath::Capture(child) => child,
            MediaIndicatorPath::VoiceDictation(child) => child,
        }
    }
}

impl From<PlacedChild<MediaGroupKey, PlayerIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<MediaGroupKey, PlayerIndicatorKey>) -> Self {
        let MediaGroupKey::Player(player) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Media(MediaIndicatorPath::Player(player, placed.child))
    }
}

impl From<PlacedChild<MediaGroupKey, AudioIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<MediaGroupKey, AudioIndicatorKey>) -> Self {
        IndicatorPath::Media(MediaIndicatorPath::Audio(placed.child))
    }
}

impl From<PlacedChild<MediaGroupKey, CapturingAppKey>> for IndicatorPath {
    fn from(placed: PlacedChild<MediaGroupKey, CapturingAppKey>) -> Self {
        IndicatorPath::Media(MediaIndicatorPath::Capture(placed.child))
    }
}

impl From<PlacedChild<MediaGroupKey, VoiceDictationIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<MediaGroupKey, VoiceDictationIndicatorKey>) -> Self {
        IndicatorPath::Media(MediaIndicatorPath::VoiceDictation(placed.child))
    }
}
