use sottomano_system_readings::{
    media_playback_audio::pipewire_audio::AudioGraphSource,
    v4l2_camera_holders::CameraHoldersSource,
};

use crate::hover_cards::latest_source_value::LatestSourceValue;

#[derive(Clone, Copy)]
pub struct WindowSounds<'audio> {
    pub graph: &'audio LatestSourceValue<AudioGraphSource>,
    pub camera_holders: &'audio LatestSourceValue<CameraHoldersSource>,
}
