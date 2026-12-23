use std::{collections::BTreeMap, future::ready, path::PathBuf};

use chrono::{NaiveDateTime, TimeDelta};
use futures::{Stream, StreamExt, TryStreamExt, stream};
use uom::si::{f64::InformationRate, information_rate::megabit_per_second};

use super::{
    appended_log_follow::appended_log_lines,
    steam_app_manifests::{InstalledSteamApp, installed_app_in_libraries, library_folder_paths},
    steam_log_lines::{
        LogLineShape, SteamAppId,
        content_log_lines::{ContentLogLine, ContentStateFlag, UpdateHold},
    },
    steam_root_location::{SteamFollowFailure, SteamRoot},
};
use crate::{
    ReadCadence, Source,
    system_protocol_clients::inotify_directory_changes::{self, WatchTarget},
};

const CONTENT_LOG_FILE: &str = "content_log.txt";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueuedUpdateHold {
    Waiting,
    Suspended,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SteamContentEntry {
    Downloading(InstalledSteamApp),
    Queued {
        installed_app: InstalledSteamApp,
        hold: QueuedUpdateHold,
    },
    Delayed {
        installed_app: InstalledSteamApp,
        update_due_at: NaiveDateTime,
    },
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SteamContentActivity {
    pub download_rate: InformationRate,
    pub entries: Vec<SteamContentEntry>,
}

#[derive(Debug, Clone, PartialEq)]
struct LoggedAppState {
    flags: Vec<ContentStateFlag>,
    hold: UpdateHold,
    logged_at: NaiveDateTime,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ContentLogState {
    app_states: BTreeMap<SteamAppId, LoggedAppState>,
    download_rate_megabits_per_second: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContentStage {
    Downloading,
    Queued(QueuedUpdateHold),
    Delayed(NaiveDateTime),
    Settled,
}

impl LoggedAppState {
    fn stage(&self) -> ContentStage {
        let flagged = |flag: &ContentStateFlag| self.flags.contains(flag);
        match self.hold {
            UpdateHold::DelayedFor(delay) if flagged(&ContentStateFlag::UpdateRequired) => {
                match TimeDelta::from_std(delay) {
                    Ok(delay) => ContentStage::Delayed(self.logged_at + delay),
                    Err(out_of_range) => {
                        tracing::debug!(?delay, %out_of_range, "Steam update delay unusable");
                        ContentStage::Settled
                    }
                }
            }
            UpdateHold::Suspended if flagged(&ContentStateFlag::UpdateQueued) => {
                ContentStage::Queued(QueuedUpdateHold::Suspended)
            }
            _ if flagged(&ContentStateFlag::UpdateRunning) => ContentStage::Downloading,
            _ if flagged(&ContentStateFlag::UpdateQueued) => {
                ContentStage::Queued(QueuedUpdateHold::Waiting)
            }
            _ => ContentStage::Settled,
        }
    }
}

impl ContentLogState {
    pub fn absorb(&mut self, logged_at: NaiveDateTime, line: ContentLogLine) {
        match line {
            ContentLogLine::StateChanged {
                app_id,
                flags,
                hold,
            } => {
                self.app_states.insert(
                    app_id,
                    LoggedAppState {
                        flags,
                        hold,
                        logged_at,
                    },
                );
            }
            ContentLogLine::DownloadRate {
                megabits_per_second,
            } => self.download_rate_megabits_per_second = megabits_per_second,
            ContentLogLine::ClientStarted => *self = ContentLogState::default(),
            ContentLogLine::UpdateStarted { .. }
            | ContentLogLine::UpdateFinished { .. }
            | ContentLogLine::UpdateCanceled { .. }
            | ContentLogLine::Unrecognised => {}
        }
    }

    fn absorb_lines(&mut self, lines: &[String]) {
        for line in lines {
            if let LogLineShape::Stamped { logged_at, message } = LogLineShape::from(line.as_str())
            {
                self.absorb(logged_at, ContentLogLine::from(message));
            }
        }
    }

    fn activity(&self, library_folders: &[PathBuf]) -> SteamContentActivity {
        let mut entries: Vec<SteamContentEntry> = self
            .app_states
            .iter()
            .filter_map(|(app_id, app_state)| {
                let installed_app = || installed_app_in_libraries(library_folders, *app_id);
                match app_state.stage() {
                    ContentStage::Settled => None,
                    ContentStage::Downloading => {
                        installed_app().map(SteamContentEntry::Downloading)
                    }
                    ContentStage::Queued(hold) => {
                        installed_app().map(|installed_app| SteamContentEntry::Queued {
                            installed_app,
                            hold,
                        })
                    }
                    ContentStage::Delayed(update_due_at) => {
                        installed_app().map(|installed_app| SteamContentEntry::Delayed {
                            installed_app,
                            update_due_at,
                        })
                    }
                }
            })
            .collect();
        entries.sort_by_key(|entry| match entry {
            SteamContentEntry::Downloading(_) => 0,
            SteamContentEntry::Queued { .. } => 1,
            SteamContentEntry::Delayed { .. } => 2,
        });
        SteamContentActivity {
            download_rate: InformationRate::new::<megabit_per_second>(
                self.download_rate_megabits_per_second,
            ),
            entries,
        }
    }
}

enum ContentChange {
    LogLines(Vec<String>),
    ManifestsWritten,
}

#[derive(Debug, Clone, Hash)]
pub struct SteamContentActivitySource;

impl Source for SteamContentActivitySource {
    type Value = SteamContentActivity;
    type SourceError = SteamFollowFailure;

    const NAME: &'static str = "Steam downloads";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<SteamContentActivity, Self::SourceError>> + Send + 'static {
        stream::once(ready(
            SteamRoot::located().ok_or(SteamFollowFailure::NotInstalled),
        ))
        .map_ok(|steam_root| {
            let library_folders =
                library_folder_paths(&steam_root).unwrap_or_else(|manifest_failure| {
                    tracing::debug!(error = %manifest_failure, "steam: manifest unreadable");
                    Vec::new()
                });
            let manifest_watches = library_folders
                .iter()
                .map(|library_folder| WatchTarget::EntriesOf(library_folder.join("steamapps")))
                .collect();
            let log_changes = appended_log_lines(steam_root.log_file(CONTENT_LOG_FILE))
                .map(|appended| appended.map(ContentChange::LogLines));
            let manifest_changes = inotify_directory_changes::changes(manifest_watches)
                .map(|written| written.map(|()| ContentChange::ManifestsWritten));
            stream::select(log_changes, manifest_changes)
                .scan(ContentLogState::default(), move |log_state, change| {
                    ready(Some(change.map(|change| {
                        if let ContentChange::LogLines(lines) = change {
                            log_state.absorb_lines(&lines);
                        }
                        log_state.activity(&library_folders)
                    })))
                })
                .map_err(SteamFollowFailure::from)
        })
        .try_flatten()
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
