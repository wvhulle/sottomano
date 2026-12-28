use sottomano_panel_nodes::group_indicators::node_tree::panel_node::PanelNode;
use sottomano_surfaces::{
    indicator_group_key::NodeName,
    indicator_keys::audio_indicators::{AudioDeviceKey, AudioIndicatorKey},
    menu_handles::menu_group_keys::MediaGroupKey,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioGraph, DefaultCandidate, DeviceDescription,
};

use super::{AudioGroup, audio_device::AudioDevice};

fn candidate_label(candidate: &DefaultCandidate) -> String {
    match &candidate.description {
        DeviceDescription::Described(description) => description.clone(),
        DeviceDescription::Undescribed => candidate.node_name.to_string(),
    }
}

impl AudioGroup {
    pub(super) fn clear_devices(&mut self) {
        self.indicators
            .retain(|key, _entry| !matches!(key, AudioIndicatorKey::Device(_)));
    }

    pub(super) fn reconcile_devices(&mut self, group_key: &MediaGroupKey, graph: &AudioGraph) {
        let candidates = graph.default_candidates();
        let labels = NodeName::numbered_namesakes(candidates.iter().map(candidate_label));
        let devices: Vec<AudioDevice> = candidates
            .into_iter()
            .zip(labels)
            .map(|(candidate, label)| {
                let device = AudioDeviceKey {
                    device_label: label.to_string(),
                    node_name: candidate.node_name,
                };
                AudioDevice::new(device, candidate.flow)
            })
            .collect();
        self.indicators.retain(|key, _entry| match key {
            AudioIndicatorKey::Device(device) => {
                devices.iter().any(|listed| listed.device == *device)
            }
            AudioIndicatorKey::AudioConnection
            | AudioIndicatorKey::SpeakerVolume
            | AudioIndicatorKey::MicrophoneVolume => true,
        });
        devices.into_iter().for_each(|device| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    AudioIndicatorKey::Device(device.device.clone()),
                    Box::new(device),
                ),
                group_key,
                &self.state,
            );
        });
    }
}
