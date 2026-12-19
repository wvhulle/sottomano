use sottomano_system_readings::media_playback_audio::pipewire_audio::AudioGraph;

#[derive(Clone, Copy)]
pub struct WindowSounds<'audio> {
    pub graph: &'audio AudioGraph,
}
