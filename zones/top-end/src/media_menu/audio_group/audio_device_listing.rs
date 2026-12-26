use std::mem::take;

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    DrawPlacement, IndicatorState, NodeAction, NodeStateMessage, PanelNode, PinState,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::NodeName,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioGraph, AudioGraphSource, AudioNodeName, DefaultCandidate, DeviceDescription, DeviceFlow,
};
use sottomano_toml_config::Config;

use super::{AudioDevice, AudioDeviceMessage, AudioGroup, AudioMessage};

pub(super) fn device_message(
    node_name: AudioNodeName,
) -> impl Fn(AudioDeviceMessage) -> AudioMessage + Clone + Send + 'static {
    move |message| AudioMessage::Device(node_name.clone(), message)
}

fn candidate_label(candidate: &DefaultCandidate) -> String {
    match &candidate.description {
        DeviceDescription::Described(description) => description.clone(),
        DeviceDescription::Undescribed => candidate.node_name.to_string(),
    }
}

impl AudioGroup {
    pub(super) fn reconcile_devices(&mut self, graph: &AudioGraph) {
        let candidates = graph.default_candidates();
        let names = NodeName::numbered_namesakes(candidates.iter().map(candidate_label));
        let mut previous_devices = take(&mut self.devices);
        self.devices = candidates
            .into_iter()
            .zip(names)
            .map(|(candidate, name)| {
                let kept = previous_devices.iter().position(|device| {
                    device.node_name == candidate.node_name && device.name == name
                });
                if let Some(position) = kept {
                    return previous_devices.swap_remove(position);
                }
                let mut state = IndicatorState::from(self.state.row_key(&name));
                self.stored.prepare(&mut state);
                AudioDevice {
                    node_name: candidate.node_name,
                    flow: candidate.flow,
                    name,
                    state,
                }
            })
            .collect();
    }

    pub(super) fn device_items<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        audio: &'node LatestSourceValue<AudioGraphSource>,
        flow: DeviceFlow,
    ) -> impl Iterator<Item = MenuItem<'node, AudioMessage>> {
        self.devices
            .iter()
            .filter(move |device| device.flow == flow)
            .map(move |device| {
                device.state.menu_item(
                    device
                        .view(
                            config,
                            clock,
                            DrawPlacement::IndicatorRow(layout),
                            audio,
                            &self.state,
                        )
                        .map(device_message(device.node_name.clone())),
                    &self.state,
                )
            })
    }

    pub(super) fn pinned_device_views<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        audio: &'node LatestSourceValue<AudioGraphSource>,
    ) -> impl Iterator<Item = Element<'node, AudioMessage>> {
        self.devices
            .iter()
            .filter(|device| device.state.effective_pin(&self.state) == PinState::Pinned)
            .map(move |device| {
                device
                    .view(config, clock, DrawPlacement::PanelItem, audio, &self.state)
                    .map(device_message(device.node_name.clone()))
            })
    }

    pub(super) fn forward_to_devices(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> Vec<NodeAction<AudioMessage>> {
        self.devices
            .iter_mut()
            .map(|device| {
                device
                    .update(
                        AudioDeviceMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(device_message(device.node_name.clone()))
            })
            .collect()
    }
}
