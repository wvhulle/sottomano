use corredo::press_actions::ConfirmButton;
use sottomano_surfaces::{
    hover_cards::latest_source_value::LatestSourceValue, icon_catalog::icon_handle::IconHandle,
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries,
    media_playback_audio::mpris_players::MediaSource,
};

use super::{lyrics::TrackLyricsLookup, seek_position::SeekBar};

pub struct CoverArt {
    pub url: String,
    pub handle: IconHandle,
}

pub enum SessionCoverArt {
    NotLoaded,
    Loaded(CoverArt),
}

pub struct PlayerReadings {
    pub lyrics: TrackLyricsLookup,
    pub cover_art: SessionCoverArt,
    pub seek_bar: SeekBar,
    pub quit_button: ConfirmButton,
}

#[derive(Clone, Copy)]
pub struct PlayerInput<'parent> {
    pub media: &'parent LatestSourceValue<MediaSource>,
    pub readings: &'parent PlayerReadings,
    pub desktop_entries: &'parent DesktopEntries,
}
