use std::{collections::HashSet, future::ready, io};

use futures::{Stream, StreamExt, TryStreamExt, stream};
use rustix::fs::statvfs;

use super::{
    steam_app_kinds::{AppInfoReadFailure, SteamAppKinds, read_app_kinds},
    steam_app_manifests::{
        SteamLibraryFolder, SteamManifestFailure, library_folder_contents, library_folder_paths,
    },
    steam_root_location::SteamRoot,
};
use crate::{
    ReadCadence, Source, SourcePresence,
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure},
    system_protocol_clients::inotify_directory_changes::{self, WatchTarget},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamLibraryFolderUsage {
    pub library_folder: SteamLibraryFolder,
    pub free_bytes: u64,
}

impl SteamLibraryFolderUsage {
    #[must_use]
    pub fn installed_bytes(&self) -> u64 {
        self.library_folder
            .installed_apps
            .iter()
            .map(|app| app.size_on_disk_bytes)
            .sum()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SteamLibraryUsage {
    pub folders: Vec<SteamLibraryFolderUsage>,
    pub app_kinds: SteamAppKinds,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum SteamLibraryReadFailure {
    #[error("no Steam installation in the home directory")]
    NotInstalled,
    #[error(transparent)]
    Watch(#[from] ChangeWatchFailure),
    #[error(transparent)]
    Manifest(#[from] SteamManifestFailure),
    #[error(transparent)]
    AppInfo(#[from] AppInfoReadFailure),
    #[error("free space of Steam library unreadable: {0}")]
    FreeSpace(io::ErrorKind),
    #[error("free space of Steam library exceeds 64 bits")]
    FreeSpaceOverflow,
}

impl From<io::Error> for SteamLibraryReadFailure {
    fn from(space_failure: io::Error) -> Self {
        Self::FreeSpace(space_failure.kind())
    }
}

fn read_library_usage(
    steam_root: &SteamRoot,
) -> Result<SteamLibraryUsage, SteamLibraryReadFailure> {
    let folders = library_folder_paths(steam_root)?
        .iter()
        .map(|folder_path| {
            let filesystem = statvfs(folder_path).map_err(io::Error::from)?;
            Ok(SteamLibraryFolderUsage {
                library_folder: library_folder_contents(folder_path),
                free_bytes: filesystem
                    .f_bavail
                    .checked_mul(filesystem.f_frsize)
                    .ok_or(SteamLibraryReadFailure::FreeSpaceOverflow)?,
            })
        })
        .collect::<Result<Vec<_>, SteamLibraryReadFailure>>()?;
    let installed_apps: HashSet<_> = folders
        .iter()
        .flat_map(|folder_usage| folder_usage.library_folder.installed_apps.iter())
        .map(|installed_app| installed_app.app_id)
        .collect();
    let app_kinds = read_app_kinds(&steam_root.app_info_file(), &installed_apps)?;
    Ok(SteamLibraryUsage { folders, app_kinds })
}

#[derive(Debug, Clone, Hash)]
pub struct SteamLibraryUsageSource;

impl Source for SteamLibraryUsageSource {
    type Value = SteamLibraryUsage;
    type SourceError = SteamLibraryReadFailure;

    const NAME: &'static str = "Steam library";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<SteamLibraryUsage, Self::SourceError>> + Send + 'static {
        stream::once(ready(
            SteamRoot::located().ok_or(SteamLibraryReadFailure::NotInstalled),
        ))
        .map_ok(|steam_root| {
            let library_watches = library_folder_paths(&steam_root)
                .unwrap_or_else(|manifest_failure| {
                    tracing::debug!(error = %manifest_failure, "steam: manifest unreadable");
                    Vec::new()
                })
                .into_iter()
                .map(|library_folder| WatchTarget::EntriesOf(library_folder.join("steamapps")))
                .chain([
                    WatchTarget::File(steam_root.library_folders_file()),
                    WatchTarget::WrittenFile(steam_root.app_info_file()),
                ])
                .collect();
            inotify_directory_changes::changes(library_watches)
                .triggered_rereads(move || ready(read_library_usage(&steam_root)))
        })
        .try_flatten()
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

impl From<SteamLibraryReadFailure> for SourcePresence {
    fn from(library_failure: SteamLibraryReadFailure) -> Self {
        match library_failure {
            SteamLibraryReadFailure::NotInstalled => SourcePresence::Absent,
            SteamLibraryReadFailure::Watch(_)
            | SteamLibraryReadFailure::Manifest(_)
            | SteamLibraryReadFailure::AppInfo(_)
            | SteamLibraryReadFailure::FreeSpace(_)
            | SteamLibraryReadFailure::FreeSpaceOverflow => SourcePresence::Present,
        }
    }
}
