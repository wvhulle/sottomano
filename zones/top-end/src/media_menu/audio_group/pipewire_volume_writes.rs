use iced::Task;
use sottomano_panel_nodes::group_indicators::{
    node_tree::NodeAction,
    slider_control::{ControlMessage, SliderAction, as_percent},
};
use sottomano_surfaces::notification_toasts::announced_change::ControlKind;
use sottomano_system_readings::media_playback_audio::pipewire_audio::{LevelRequest, LevelTarget};
use sottomano_toml_config::percentage::Percentage;

use super::{AudioMessage, channel_level_control::ChannelSliders};
use crate::media_menu::audio_session::AudioSession;

impl ChannelSliders {
    pub(super) fn channel_control(
        &mut self,
        kind: ControlKind,
        control_message: ControlMessage,
        audio_session: &AudioSession,
        scroll_step: Percentage,
    ) -> NodeAction<AudioMessage> {
        let slider = match kind {
            ControlKind::Sink => &mut self.speaker,
            ControlKind::Source => &mut self.microphone,
        };
        slider.scroll_by(scroll_step);
        let action = slider.update(control_message);
        if let SliderAction::Opened = action {
            match kind {
                ControlKind::Sink => self.microphone.close(),
                ControlKind::Source => self.speaker.close(),
            }
            return NodeAction::None;
        }
        let level_target = kind.target();
        match action {
            SliderAction::WriteLevel(value) => {
                write_volume(audio_session, kind, level_target, value).into()
            }
            SliderAction::SecondaryPressed => {
                audio_session.toggle_mute(level_target);
                NodeAction::None
            }
            SliderAction::Opened | SliderAction::None => NodeAction::None,
        }
    }
}

fn write_volume(
    audio_session: &AudioSession,
    kind: ControlKind,
    level_target: LevelTarget,
    value: f32,
) -> Task<AudioMessage> {
    let written = audio_session
        .change_level(level_target, LevelRequest::SetVolume(as_percent(value)))
        .map(drop);
    ControlMessage::write_level("audio set volume", value, async move { written }).map(
        move |control_message| AudioMessage::VolumeControlled {
            kind,
            control: control_message,
        },
    )
}
