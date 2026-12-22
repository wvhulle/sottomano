use sottomano_panel_nodes::group_indicators::slider_control::{
    ControlMessage, SliderActivity, SliderControl, percent_f,
};
use sottomano_surfaces::glyph_icons::phosphor::{Phosphor, Weight};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioGraph, DefaultChannel, MuteState, OutputKind,
};

pub(super) fn audio_output_icon(graph: &AudioGraph) -> Phosphor {
    let sink_mute_state = match graph.sink() {
        DefaultChannel::Resolved(sink) => sink.mute_state,
        DefaultChannel::Listing | DefaultChannel::NoDevice | DefaultChannel::Unchosen => {
            MuteState::Audible
        }
    };
    match graph.output_kind() {
        OutputKind::Speaker => match sink_mute_state {
            MuteState::Muted => Phosphor::SpeakerX(Weight::Regular),
            MuteState::Audible => Phosphor::SpeakerHigh(Weight::Regular),
        },
        OutputKind::Headphones => Phosphor::Headphones(Weight::Regular),
        OutputKind::Headset => Phosphor::Headset(Weight::Regular),
        OutputKind::Display => Phosphor::Television(Weight::Regular),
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
