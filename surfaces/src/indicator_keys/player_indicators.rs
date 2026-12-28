use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source, media_playback_audio::lrclib_synced_lyrics::TrackLyricsSource,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum PlayerIndicatorKey {
    Track,
    Lyrics,
    Position,
    Shuffle,
    PreviousTrack,
    PlayOrPause,
    NextTrack,
    Loop,
    Stop,
    Quit,
}

impl Display for PlayerIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            PlayerIndicatorKey::Track => "Track",
            PlayerIndicatorKey::Lyrics => TrackLyricsSource::NAME,
            PlayerIndicatorKey::Position => "Position",
            PlayerIndicatorKey::Shuffle => "Shuffle",
            PlayerIndicatorKey::PreviousTrack => "Previous track",
            PlayerIndicatorKey::PlayOrPause => "Play or pause",
            PlayerIndicatorKey::NextTrack => "Next track",
            PlayerIndicatorKey::Loop => "Loop",
            PlayerIndicatorKey::Stop => "Stop",
            PlayerIndicatorKey::Quit => "Quit",
        })
    }
}
