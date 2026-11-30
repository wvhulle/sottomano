use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioState, DefaultChannel, MuteState, OutputKind,
};

use crate::group_indicators::slider_control::{
    ControlMessage, SliderActivity, SliderControl, percent_f,
};

pub(super) fn audio_output_icon(state: &AudioState) -> Phosphor {
    let sink_mute_state = match &state.sink {
        DefaultChannel::Resolved(sink) => sink.mute_state,
        DefaultChannel::Unresolved => MuteState::Audible,
    };
    match state.output_kind {
        OutputKind::Speaker => match sink_mute_state {
            MuteState::Muted => Phosphor::SpeakerX(Weight::Regular),
            MuteState::Audible => Phosphor::SpeakerHigh(Weight::Regular),
        },
        OutputKind::Headphones => Phosphor::Headphones(Weight::Regular),
        OutputKind::Headset => Phosphor::Headset(Weight::Regular),
        OutputKind::Display => Phosphor::Television(Weight::Regular),
    }
}

impl From<MuteState> for SliderActivity {
    fn from(mute_state: MuteState) -> Self {
        match mute_state {
            MuteState::Muted => SliderActivity::Inactive,
            MuteState::Audible => SliderActivity::Active,
        }
    }
}

pub(super) fn input_glyph(_value: f32, slider_activity: SliderActivity) -> Phosphor {
    match slider_activity {
        SliderActivity::Inactive => Phosphor::MicrophoneSlash(Weight::Regular),
        SliderActivity::Active => Phosphor::Microphone(Weight::Regular),
    }
}

pub(super) fn feed(control: &mut SliderControl, channel: &DefaultChannel) {
    if let DefaultChannel::Resolved(sample) = channel {
        control.update(ControlMessage::Sample(percent_f(sample.percent)));
        control.update(ControlMessage::Activity(SliderActivity::from(
            sample.mute_state,
        )));
    }
}
