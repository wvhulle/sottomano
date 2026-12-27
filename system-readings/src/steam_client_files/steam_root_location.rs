use std::{env, path::PathBuf};

use procfs::{ProcError, process::Process};
use sottomano_system_ids::ProcessId;

use crate::{
    SourcePresence, source_loops::ChangeWatchFailure,
    system_protocol_clients::sysfs_attribute_reads,
};

const STEAM_ROOT_CANDIDATES: [&str; 2] = [".local/share/Steam", ".steam/steam"];
const STEAM_PID_FILE: &str = ".steam/steam.pid";
const STEAM_REGISTRY_FILE: &str = ".steam/registry.vdf";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SteamRoot {
    pub root_directory: PathBuf,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum SteamFollowFailure {
    #[error("no Steam installation in the home directory")]
    NotInstalled,
    #[error(transparent)]
    Watch(#[from] ChangeWatchFailure),
}

impl From<SteamFollowFailure> for SourcePresence {
    fn from(follow_failure: SteamFollowFailure) -> Self {
        match follow_failure {
            SteamFollowFailure::NotInstalled => SourcePresence::Absent,
            SteamFollowFailure::Watch(_) => SourcePresence::Present,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamClientPresence {
    Running,
    Stopped,
}

fn home_directory() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from)
}

impl SteamRoot {
    #[must_use]
    pub fn located() -> Option<Self> {
        let home = home_directory()?;
        STEAM_ROOT_CANDIDATES
            .iter()
            .map(|candidate| home.join(candidate))
            .find(|root_directory| root_directory.join("config").is_dir())
            .map(|root_directory| SteamRoot { root_directory })
    }

    #[must_use]
    pub fn registry_file() -> Option<PathBuf> {
        Some(home_directory()?.join(STEAM_REGISTRY_FILE))
    }

    #[must_use]
    pub fn log_file(&self, log_name: &str) -> PathBuf {
        self.root_directory.join("logs").join(log_name)
    }

    #[must_use]
    pub fn config_file(&self, file_name: &str) -> PathBuf {
        self.root_directory.join("config").join(file_name)
    }

    #[must_use]
    pub fn app_info_file(&self) -> PathBuf {
        self.root_directory.join("appcache").join("appinfo.vdf")
    }

    #[must_use]
    pub fn library_folders_file(&self) -> PathBuf {
        self.root_directory
            .join("steamapps")
            .join("libraryfolders.vdf")
    }
}

impl SteamClientPresence {
    #[must_use]
    pub fn current() -> Self {
        let Some(home) = home_directory() else {
            return SteamClientPresence::Stopped;
        };
        let Some(pid_text) = sysfs_attribute_reads::read_trimmed(home.join(STEAM_PID_FILE)) else {
            return SteamClientPresence::Stopped;
        };
        let Ok(process_id) = pid_text.parse::<ProcessId>().inspect_err(|parse_failure| {
            tracing::debug!(pid_text, error = %parse_failure, "steam: pid file holds no process id");
        }) else {
            return SteamClientPresence::Stopped;
        };
        match Process::try_from(process_id) {
            Ok(_) => SteamClientPresence::Running,
            Err(ProcError::NotFound(_)) => SteamClientPresence::Stopped,
            Err(open_failure) => {
                tracing::debug!(%process_id, error = %open_failure, "steam: client process unreadable");
                SteamClientPresence::Stopped
            }
        }
    }
}
