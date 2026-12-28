use sottomano_panel_nodes::group_indicators::{
    node_tree::{KeyedChildEvent, KeyedGroupMessage, NodeStateMessage},
    slider_control::ControlMessage,
};
use sottomano_surfaces::{
    indicator_keys::audio_indicators::AudioIndicatorKey,
    menu_handles::menu_group_keys::MediaGroupKey,
    notification_toasts::announced_change::ControlKind,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{AudioNodeName, DeviceFlow};

use crate::media_menu::menu_routing::MediaMenuMessage;

#[derive(Debug, Clone)]
pub enum AudioIndicatorMessage {
    VolumeControlled {
        kind: ControlKind,
        control: ControlMessage,
    },
    MakeDefault {
        flow: DeviceFlow,
        node_name: AudioNodeName,
    },
}

#[derive(Debug, Clone)]
pub enum AudioMessage {
    VolumeControlled {
        kind: ControlKind,
        control: ControlMessage,
    },
    Indicator(KeyedChildEvent<AudioIndicatorKey, AudioIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<AudioIndicatorKey, AudioIndicatorMessage>> for AudioMessage {
    fn from(event: KeyedChildEvent<AudioIndicatorKey, AudioIndicatorMessage>) -> Self {
        AudioMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for AudioMessage {
    fn from(message: NodeStateMessage) -> Self {
        AudioMessage::State(message)
    }
}

impl From<KeyedGroupMessage<MediaGroupKey, AudioMessage>> for MediaMenuMessage {
    fn from(keyed: KeyedGroupMessage<MediaGroupKey, AudioMessage>) -> Self {
        MediaMenuMessage::Audio(keyed.message)
    }
}

impl TryFrom<MediaMenuMessage> for AudioMessage {
    type Error = MediaMenuMessage;

    fn try_from(message: MediaMenuMessage) -> Result<Self, MediaMenuMessage> {
        match message {
            MediaMenuMessage::Audio(message) => Ok(message),
            other => Err(other),
        }
    }
}
