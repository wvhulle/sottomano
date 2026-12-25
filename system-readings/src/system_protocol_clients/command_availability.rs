use std::path::Path;

use sottomano_app_integration::finished_commands;
use sottomano_compositor_model::program_launches::{CommandPresence, command_presence};

use crate::{
    SourcePresence, backing_service_availability::Availability, source_loops::ChangeWatchFailure,
};

#[derive(Debug, Clone, thiserror::Error)]
pub enum WatchedCommandError {
    #[error("{0}")]
    Command(#[from] finished_commands::Error),
    #[error("{0}")]
    ChangeWatch(#[from] ChangeWatchFailure),
}

#[must_use]
pub fn program_availability(program: &str) -> Availability {
    match command_presence(Path::new(program)) {
        CommandPresence::Installed(_) => Availability::Available,
        CommandPresence::Missing => Availability::Unavailable,
    }
}

impl From<WatchedCommandError> for SourcePresence {
    fn from(failure: WatchedCommandError) -> Self {
        match failure {
            WatchedCommandError::Command(finished_commands::Error::NotInstalled { .. }) => {
                SourcePresence::Absent
            }
            _ => SourcePresence::Present,
        }
    }
}
