use std::{collections::HashMap, sync::Arc};

use sottomano_panel_menus::panel_menus::menu_routing::PanelMenusMessage;
use sottomano_panel_nodes::group_menus::group_menu_state::GroupMenuTopic;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_group_identity::IndicatorGroupFamily,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioState, ChannelLevels, DefaultChannel, DeviceDescription, MuteState, OutputKind, Peaks,
};
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_top_end_zone::{
    TopEndMessage,
    media_menu::{audio_group::AudioMessage, menu_routing::MediaMenuMessage},
};

use crate::{
    fixtures::{cycled, sample},
    showcase_message::ShowcaseMessage,
    showcased_group::{MenuSeed, ShowcasedGroup},
};

const OUTPUT_PEAKS: &[f32] = &[0.55, 0.72, 0.4, 0.63, 0.5];
const INPUT_PEAKS: &[f32] = &[0.2, 0.05, 0.3, 0.1];

fn media_message(message: AudioMessage) -> PanelMenusMessage {
    PanelMenusMessage::TopEnd(TopEndMessage::Media(MediaMenuMessage::Audio(message)))
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: GroupMenuTopic::Media,
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Audio],
        messages: [
            AudioMessage::Sampled(AudioState {
                sink: DefaultChannel::Resolved(ChannelLevels {
                    percent: 64,
                    mute_state: MuteState::Audible,
                    device: DeviceDescription::Described("Built-in Audio Analog Stereo".to_owned()),
                }),
                source: DefaultChannel::Resolved(ChannelLevels {
                    percent: 38,
                    mute_state: MuteState::Audible,
                    device: DeviceDescription::Described("Blue Yeti".to_owned()),
                }),
                output_kind: OutputKind::Headphones,
                windows: Arc::new(HashMap::new()),
            }),
            peaks(0),
        ]
        .into_iter()
        .map(media_message)
        .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

pub fn live(clock: Clock) -> Vec<ShowcaseMessage> {
    let tick = sample(clock);
    vec![ShowcaseMessage::PanelMenus(media_message(peaks(tick)))]
}

fn peaks(tick: u32) -> AudioMessage {
    AudioMessage::Peaks(Peaks {
        output: cycled(OUTPUT_PEAKS, tick),
        input: cycled(INPUT_PEAKS, tick),
    })
}
