use std::ops::{Index, RangeInclusive};

use sottomano_panel_nodes::group_indicators::slider_control::{
    ControlMessage, SliderActivity, SliderControl, as_percent, percent_f,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    notification_toasts::announced_change::ControlKind,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    AudioGraph, DefaultChannel, MuteState, OutputKind, Peaks,
};
use sottomano_toml_config::severity::Crossing;

const VOLUME_RANGE: RangeInclusive<f32> = 0.0..=100.0;

pub(super) const fn channel_glyph(kind: ControlKind) -> Phosphor {
    match kind {
        ControlKind::Sink => Phosphor::SpeakerHigh(Weight::Regular),
        ControlKind::Source => Phosphor::Microphone(Weight::Regular),
    }
}

pub struct ChannelSliders {
    pub speaker: SliderControl,
    pub microphone: SliderControl,
}

impl Default for ChannelSliders {
    fn default() -> Self {
        Self {
            speaker: SliderControl::new(
                "Speaker volume",
                VOLUME_RANGE,
                channel_glyph(ControlKind::Sink),
            )
            .right_click("mute or unmute")
            .readout(|value, _| format!("{}%", as_percent(value)))
            .limited_by(Crossing::AtOrAbove, |config| {
                config.panel_menus.media.audio.speaker_level
            })
            .announces_level("Speaker"),
            microphone: SliderControl::new(
                "Microphone volume",
                VOLUME_RANGE,
                channel_glyph(ControlKind::Source),
            )
            .right_click("mute or unmute")
            .readout(|value, _| format!("{}%", as_percent(value)))
            .glyph(input_glyph)
            .limited_by(Crossing::AtOrBelow, |config| {
                config.panel_menus.media.audio.microphone_level
            })
            .announces_level("Microphone"),
        }
    }
}

impl Index<ControlKind> for ChannelSliders {
    type Output = SliderControl;

    fn index(&self, kind: ControlKind) -> &Self::Output {
        match kind {
            ControlKind::Sink => &self.speaker,
            ControlKind::Source => &self.microphone,
        }
    }
}

impl ChannelSliders {
    pub(super) fn meter(&mut self, peaks: Peaks) {
        self.speaker.update(ControlMessage::PeakLevel(peaks.output));
        self.microphone
            .update(ControlMessage::PeakLevel(peaks.input));
    }

    pub(super) fn follow_graph(&mut self, graph: &AudioGraph) {
        feed(&mut self.speaker, &graph.sink());
        feed(&mut self.microphone, &graph.source());
        self.speaker.set_icon(audio_output_icon(graph));
    }

    pub(super) fn close(&mut self) {
        self.speaker.close();
        self.microphone.close();
    }
}

fn audio_output_icon(graph: &AudioGraph) -> Phosphor {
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

fn input_glyph(_value: f32, slider_activity: SliderActivity) -> Phosphor {
    match slider_activity {
        SliderActivity::Inactive => Phosphor::MicrophoneSlash(Weight::Regular),
        SliderActivity::Active => Phosphor::Microphone(Weight::Regular),
    }
}

fn feed(control: &mut SliderControl, channel: &DefaultChannel) {
    if let DefaultChannel::Resolved(sample) = channel {
        control.update(ControlMessage::SourceReported(percent_f(sample.percent)));
        control.update(ControlMessage::Activity(SliderActivity::from(
            sample.mute_state,
        )));
    }
}
