use sottomano_system_readings::{
    media_playback_audio::pipewire_audio::AudioGraph, v4l2_camera_holders::CameraHolders,
};

use crate::hover_cards::latest_source_value::LatestSourceValue;

#[derive(Clone, Copy)]
pub struct WindowSounds<'audio> {
    pub graph: &'audio LatestSourceValue<AudioGraph>,
    pub camera_holders: &'audio LatestSourceValue<CameraHolders>,
}
