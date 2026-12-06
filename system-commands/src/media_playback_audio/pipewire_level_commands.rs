use sottomano_system_readings::media_playback_audio::pipewire_audio::{
    CommandKind, Commands, Target,
};
use tokio::task::JoinError;

use crate::sink_write_errors::WorkerEnding;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VolumeChangeFailure {
    #[error("the pipewire loop did not answer the volume change")]
    Unanswered,
    #[error("the volume change task {0}")]
    WorkerStopped(WorkerEnding),
}

impl From<JoinError> for VolumeChangeFailure {
    fn from(join_error: JoinError) -> Self {
        VolumeChangeFailure::WorkerStopped(WorkerEnding::from(join_error))
    }
}

pub fn set_volume(
    commands: &Commands,
    target: Target,
    percent: i64,
) -> Result<i64, VolumeChangeFailure> {
    commands
        .request_level_change(target, CommandKind::SetVolume(percent.clamp(0, 100)))
        .ok_or(VolumeChangeFailure::Unanswered)
}

#[must_use]
pub fn adjust_volume(commands: &Commands, target: Target, delta: i64) -> Option<i64> {
    commands.request_level_change(target, CommandKind::AdjustVolume(delta))
}

#[must_use]
pub fn toggle_mute(commands: &Commands, target: Target) -> Option<i64> {
    commands.request_level_change(target, CommandKind::ToggleMute)
}
