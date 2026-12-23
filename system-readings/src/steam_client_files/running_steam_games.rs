use std::{
    collections::{BTreeMap, BTreeSet},
    future::ready,
    path::PathBuf,
};

use chrono::NaiveDateTime;
use futures::{Stream, StreamExt, TryStreamExt, stream};
use procfs::{ProcError, process::Process};
use sottomano_system_ids::ProcessId;

use super::{
    appended_log_follow::appended_log_lines,
    steam_app_manifests::{InstalledSteamApp, installed_app_in_libraries, library_folder_paths},
    steam_log_lines::{LogLineShape, SteamAppId, game_process_log_lines::GameProcessLogLine},
    steam_root_location::{SteamClientPresence, SteamFollowFailure, SteamRoot},
};
use crate::{ReadCadence, Source};

const GAME_PROCESS_LOG_FILE: &str = "gameprocess_log.txt";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningSteamGame {
    pub app_id: SteamAppId,
    pub launched_at: NaiveDateTime,
    pub tracked_processes: Vec<TrackedGameProcess>,
    pub installed_app: InstalledSteamApp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedGameProcess {
    pub process_id: ProcessId,
    pub command_name: String,
}

fn live_tracked_processes(process_ids: &BTreeSet<ProcessId>) -> Vec<TrackedGameProcess> {
    process_ids
        .iter()
        .filter_map(|process_id| {
            match Process::try_from(*process_id).and_then(|process| process.stat()) {
                Ok(stat) => Some(TrackedGameProcess {
                    process_id: *process_id,
                    command_name: stat.comm,
                }),
                Err(ProcError::NotFound(_)) => None,
                Err(stat_failure) => {
                    tracing::debug!(%process_id, error = %stat_failure, "steam: tracked game process unreadable");
                    None
                }
            }
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunningSteamGames {
    pub games: Vec<RunningSteamGame>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TrackedApp {
    launched_at: NaiveDateTime,
    tracked_process_ids: BTreeSet<ProcessId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameProcessLogState {
    tracked_apps: BTreeMap<SteamAppId, TrackedApp>,
}

impl GameProcessLogState {
    pub fn absorb(&mut self, logged_at: NaiveDateTime, line: GameProcessLogLine) {
        match line {
            GameProcessLogLine::TrackingStarted { app_id, process_id } => {
                self.tracked_apps
                    .entry(app_id)
                    .or_insert_with(|| TrackedApp {
                        launched_at: logged_at,
                        tracked_process_ids: BTreeSet::new(),
                    })
                    .tracked_process_ids
                    .insert(process_id);
            }
            GameProcessLogLine::TrackingStopped { app_id, process_id } => {
                if let Some(tracked_app) = self.tracked_apps.get_mut(&app_id) {
                    tracked_app.tracked_process_ids.remove(&process_id);
                }
            }
            GameProcessLogLine::RemovedFromRunning { app_id } => {
                self.tracked_apps.remove(&app_id);
            }
            GameProcessLogLine::ClientStarted => self.tracked_apps.clear(),
            GameProcessLogLine::Unrecognised => {}
        }
    }

    fn absorb_lines(&mut self, lines: &[String]) {
        for line in lines {
            if let LogLineShape::Stamped { logged_at, message } = LogLineShape::from(line.as_str())
            {
                self.absorb(logged_at, GameProcessLogLine::from(message));
            }
        }
    }

    fn running_games(&self, library_folders: &[PathBuf]) -> RunningSteamGames {
        if SteamClientPresence::current() == SteamClientPresence::Stopped {
            return RunningSteamGames::default();
        }
        RunningSteamGames {
            games: self
                .tracked_apps
                .iter()
                .filter_map(|(app_id, tracked_app)| {
                    Some(RunningSteamGame {
                        app_id: *app_id,
                        launched_at: tracked_app.launched_at,
                        tracked_processes: live_tracked_processes(&tracked_app.tracked_process_ids),
                        installed_app: installed_app_in_libraries(library_folders, *app_id)?,
                    })
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct RunningSteamGamesSource;

impl Source for RunningSteamGamesSource {
    type Value = RunningSteamGames;
    type SourceError = SteamFollowFailure;

    const NAME: &'static str = "running Steam games";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<RunningSteamGames, Self::SourceError>> + Send + 'static {
        stream::once(ready(
            SteamRoot::located().ok_or(SteamFollowFailure::NotInstalled),
        ))
        .map_ok(|steam_root| {
            let library_folders =
                library_folder_paths(&steam_root).unwrap_or_else(|manifest_failure| {
                    tracing::debug!(error = %manifest_failure, "steam: manifest unreadable");
                    Vec::new()
                });
            appended_log_lines(steam_root.log_file(GAME_PROCESS_LOG_FILE))
                .scan(
                    GameProcessLogState::default(),
                    move |log_state, appended| {
                        ready(Some(appended.map(|lines| {
                            log_state.absorb_lines(&lines);
                            log_state.running_games(&library_folders)
                        })))
                    },
                )
                .map_err(SteamFollowFailure::from)
        })
        .try_flatten()
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
