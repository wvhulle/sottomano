use std::{
    fmt::{self, Display},
    fs,
    future::ready,
    io,
    path::{Path, PathBuf},
};

use futures::{Stream, StreamExt, TryStreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::error::Category;

use super::{
    keyvalues_text_parser::{KeyValuesBlock, KeyValuesValue},
    steam_app_manifests::{SteamManifestFailure, keyvalues_file},
    steam_log_lines::SteamAppId,
    steam_root_location::SteamRoot,
};
use crate::{
    ReadCadence, Source, SourcePresence,
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure},
    system_protocol_clients::inotify_directory_changes::{self, WatchTarget},
};

const COLLECTION_KEY_PREFIX: &str = "user-collections.";
const HIDDEN_COLLECTION_ID: &str = "hidden";
const REGISTRY_STEAM_PATH: [&str; 5] = ["Registry", "HKCU", "Software", "Valve", "Steam"];
const ACCOUNT_NUMBER_BITS: u64 = 0xFFFF_FFFF;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize, Serialize)]
#[serde(transparent)]
pub struct SteamCollectionId(String);

impl From<String> for SteamCollectionId {
    fn from(collection_id: String) -> Self {
        SteamCollectionId(collection_id)
    }
}

impl Display for SteamCollectionId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectionMembership {
    HandPicked(Vec<SteamAppId>),
    Filtered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamCollection {
    pub collection_id: SteamCollectionId,
    pub name: String,
    pub membership: CollectionMembership,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SteamCollections {
    pub collections: Vec<SteamCollection>,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum SteamCollectionsReadFailure {
    #[error("no Steam installation in the home directory")]
    NotInstalled,
    #[error(transparent)]
    Watch(#[from] ChangeWatchFailure),
    #[error(transparent)]
    AccountFile(#[from] SteamManifestFailure),
    #[error("no Steam account is signed in")]
    NoSignedInAccount,
    #[error("Steam collections {path} unreadable: {read_failure}")]
    Read {
        path: PathBuf,
        read_failure: io::ErrorKind,
    },
    #[error("Steam collections {path} malformed at line {line}: {category:?}")]
    Malformed {
        path: PathBuf,
        line: usize,
        category: Category,
    },
}

#[derive(Deserialize)]
struct CloudStorageEntry {
    value: Option<String>,
}

#[derive(Deserialize)]
struct StoredCollection {
    id: SteamCollectionId,
    name: String,
    #[serde(default)]
    added: Vec<u32>,
    #[serde(rename = "filterSpec")]
    filter_spec: Option<serde_json::Value>,
}

impl From<StoredCollection> for SteamCollection {
    fn from(stored: StoredCollection) -> Self {
        let membership = match stored.filter_spec {
            Some(_) => CollectionMembership::Filtered,
            None => CollectionMembership::HandPicked(
                stored
                    .added
                    .into_iter()
                    .map(|number| SteamAppId { number })
                    .collect(),
            ),
        };
        SteamCollection {
            collection_id: stored.id,
            name: stored.name,
            membership,
        }
    }
}

pub fn parse_collections(cloud_storage_json: &str) -> Result<SteamCollections, serde_json::Error> {
    let entries: Vec<(String, CloudStorageEntry)> = serde_json::from_str(cloud_storage_json)?;
    let collections = entries
        .into_iter()
        .filter(|(key, _)| key.starts_with(COLLECTION_KEY_PREFIX))
        .filter_map(|(_, entry)| entry.value)
        .map(|value| serde_json::from_str::<StoredCollection>(&value))
        .filter(|parsed| !matches!(parsed, Ok(stored) if stored.id.0 == HIDDEN_COLLECTION_ID))
        .map(|parsed| parsed.map(SteamCollection::from))
        .collect::<Result<_, _>>()?;
    Ok(SteamCollections { collections })
}

fn signed_in_account_directory(
    steam_root: &SteamRoot,
    registry_file: &Path,
) -> Result<PathBuf, SteamCollectionsReadFailure> {
    let registry = keyvalues_file(registry_file)?;
    let account_name = REGISTRY_STEAM_PATH
        .iter()
        .try_fold(&registry, |block, key| block.block(key))
        .and_then(|steam_block| steam_block.text("AutoLoginUser"))
        .filter(|account_name| !account_name.is_empty())
        .ok_or(SteamCollectionsReadFailure::NoSignedInAccount)?;
    let login_users = keyvalues_file(&steam_root.config_file("loginusers.vdf"))?;
    let users: &KeyValuesBlock = login_users
        .block("users")
        .ok_or(SteamCollectionsReadFailure::NoSignedInAccount)?;
    let steam_id: u64 = users
        .entries
        .iter()
        .find_map(|entry| match &entry.value {
            KeyValuesValue::Block(user) if user.text("AccountName") == Some(account_name) => {
                entry
                    .key
                    .parse()
                    .inspect_err(|parse_failure| {
                        tracing::debug!(key = %entry.key, error = %parse_failure, "steam: login user key is no SteamID");
                    })
                    .ok()
            }
            KeyValuesValue::Block(_) | KeyValuesValue::Text(_) => None,
        })
        .ok_or(SteamCollectionsReadFailure::NoSignedInAccount)?;
    Ok(steam_root
        .root_directory
        .join("userdata")
        .join((steam_id & ACCOUNT_NUMBER_BITS).to_string()))
}

fn collections_file(account_directory: &Path) -> PathBuf {
    account_directory
        .join("config")
        .join("cloudstorage")
        .join("cloud-storage-namespace-1.json")
}

fn read_collections(
    steam_root: &SteamRoot,
    registry_file: &Path,
) -> Result<SteamCollections, SteamCollectionsReadFailure> {
    let path = collections_file(&signed_in_account_directory(steam_root, registry_file)?);
    let cloud_storage_json = match fs::read_to_string(&path) {
        Err(read_failure) if read_failure.kind() == io::ErrorKind::NotFound => {
            return Ok(SteamCollections::default());
        }
        Err(read_failure) => {
            return Err(SteamCollectionsReadFailure::Read {
                path,
                read_failure: read_failure.kind(),
            });
        }
        Ok(cloud_storage_json) => cloud_storage_json,
    };
    parse_collections(&cloud_storage_json).map_err(|shape_failure| {
        SteamCollectionsReadFailure::Malformed {
            path,
            line: shape_failure.line(),
            category: shape_failure.classify(),
        }
    })
}

struct SteamAccountFiles {
    steam_root: SteamRoot,
    registry_file: PathBuf,
}

fn located_account_files() -> Result<SteamAccountFiles, SteamCollectionsReadFailure> {
    let steam_root = SteamRoot::located().ok_or(SteamCollectionsReadFailure::NotInstalled)?;
    let registry_file =
        SteamRoot::registry_file().ok_or(SteamCollectionsReadFailure::NotInstalled)?;
    Ok(SteamAccountFiles {
        steam_root,
        registry_file,
    })
}

#[derive(Debug, Clone, Hash)]
pub struct SteamCollectionsSource;

impl Source for SteamCollectionsSource {
    type Value = SteamCollections;
    type SourceError = SteamCollectionsReadFailure;

    const NAME: &'static str = "Steam collections";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<SteamCollections, Self::SourceError>> + Send + 'static {
        stream::once(ready(located_account_files()))
            .map_ok(|account_files| {
                let SteamAccountFiles {
                    steam_root,
                    registry_file,
                } = account_files;
                let account_watch = signed_in_account_directory(&steam_root, &registry_file)
                    .inspect_err(|account_failure| {
                        tracing::debug!(error = %account_failure, "steam: signed-in account unknown");
                    })
                    .ok()
                    .map(|account_directory| {
                        WatchTarget::WrittenFile(collections_file(&account_directory))
                    });
                let watches = [WatchTarget::WrittenFile(registry_file.clone())]
                    .into_iter()
                    .chain(account_watch)
                    .collect();
                inotify_directory_changes::changes(watches).triggered_rereads(move || {
                    ready(read_collections(&steam_root, &registry_file))
                })
            })
            .try_flatten()
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

impl From<SteamCollectionsReadFailure> for SourcePresence {
    fn from(collections_failure: SteamCollectionsReadFailure) -> Self {
        match collections_failure {
            SteamCollectionsReadFailure::NotInstalled => SourcePresence::Absent,
            SteamCollectionsReadFailure::Watch(_)
            | SteamCollectionsReadFailure::AccountFile(_)
            | SteamCollectionsReadFailure::NoSignedInAccount
            | SteamCollectionsReadFailure::Read { .. }
            | SteamCollectionsReadFailure::Malformed { .. } => SourcePresence::Present,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOUD_STORAGE: &str = r#"[
        ["user-collections.favorite", {"key": "user-collections.favorite", "timestamp": 1, "value": "{\"id\":\"favorite\",\"name\":\"Favorites\",\"added\":[620,730],\"removed\":[]}", "version": "1"}],
        ["user-collections.hidden", {"key": "user-collections.hidden", "timestamp": 1, "value": "{\"id\":\"hidden\",\"name\":\"Hidden\",\"added\":[550],\"removed\":[]}", "version": "1"}],
        ["user-collections.uc-abc", {"key": "user-collections.uc-abc", "timestamp": 1, "value": "{\"id\":\"uc-abc\",\"name\":\"Strategy\",\"added\":[],\"removed\":[],\"filterSpec\":{\"nFormatVersion\":2}}", "version": "1"}],
        ["user-collections.uc-gone", {"key": "user-collections.uc-gone", "timestamp": 1, "is_deleted": true, "version": "1"}],
        ["showcases-version", {"key": "showcases-version", "timestamp": 1, "value": "1", "version": "1"}]
    ]"#;

    #[test]
    fn hand_picked_and_filtered_collections_are_kept_while_hidden_and_deleted_are_dropped() {
        assert_eq!(
            parse_collections(CLOUD_STORAGE).unwrap().collections,
            vec![
                SteamCollection {
                    collection_id: SteamCollectionId::from("favorite".to_owned()),
                    name: "Favorites".to_owned(),
                    membership: CollectionMembership::HandPicked(vec![
                        SteamAppId { number: 620 },
                        SteamAppId { number: 730 },
                    ]),
                },
                SteamCollection {
                    collection_id: SteamCollectionId::from("uc-abc".to_owned()),
                    name: "Strategy".to_owned(),
                    membership: CollectionMembership::Filtered,
                },
            ]
        );
    }
}
