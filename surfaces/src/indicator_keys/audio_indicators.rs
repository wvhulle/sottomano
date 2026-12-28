use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    media_playback_audio::pipewire_audio::{AudioGraphSource, AudioNodeName},
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AudioDeviceKey {
    pub device_label: String,
    pub node_name: AudioNodeName,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AudioIndicatorKey {
    AudioConnection,
    SpeakerVolume,
    MicrophoneVolume,
    Device(AudioDeviceKey),
}

impl Display for AudioIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            AudioIndicatorKey::AudioConnection => AudioGraphSource::NAME,
            AudioIndicatorKey::SpeakerVolume => "Speaker volume",
            AudioIndicatorKey::MicrophoneVolume => "Microphone volume",
            AudioIndicatorKey::Device(device) => &device.device_label,
        })
    }
}
