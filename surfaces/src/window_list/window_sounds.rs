use std::collections::HashMap;

use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    WindowAudio, WindowSpectrum,
};

#[derive(Clone, Copy)]
pub struct WindowSounds<'audio> {
    pub states: &'audio HashMap<i32, WindowAudio>,
    pub spectra: &'audio HashMap<i32, WindowSpectrum>,
}
