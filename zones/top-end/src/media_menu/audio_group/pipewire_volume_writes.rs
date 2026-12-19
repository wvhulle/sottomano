use iced::Task;
use sottomano_panel_nodes::group_indicators::slider_control::{
    ControlMessage, as_percent, percent_f,
};
use sottomano_system_readings::media_playback_audio::pipewire_audio::{LevelRequest, LevelTarget};

use super::{AudioMessage, ControlKind, channel_message};
use crate::media_menu::audio_session::AudioSession;

pub(super) fn write_volume(
    audio_session: &AudioSession,
    kind: ControlKind,
    level_target: LevelTarget,
    value: f32,
) -> Task<AudioMessage> {
    let written = audio_session
        .change_level(level_target, LevelRequest::SetVolume(as_percent(value)))
        .map(drop);
    ControlMessage::commit("audio set volume", value, async move { written })
        .map(move |control_message| channel_message(kind, control_message))
}

pub(super) fn nudge_volume(
    audio_session: &AudioSession,
    kind: ControlKind,
    level_target: LevelTarget,
    delta: f32,
) -> Task<AudioMessage> {
    let adjusted = match audio_session
        .change_level(level_target, LevelRequest::AdjustVolume(as_percent(delta)))
    {
        Ok(percent) => ControlMessage::Adjusted(percent_f(percent)),
        Err(write_failure) => {
            tracing::warn!(error = %write_failure, "audio: volume not adjusted");
            ControlMessage::AdjustFailed
        }
    };
    Task::done(channel_message(kind, adjusted))
}
