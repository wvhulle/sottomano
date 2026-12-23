use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, DirEntry},
    future::ready,
    path::{Path, PathBuf},
    time::Duration,
};

use futures::{Stream, StreamExt};

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    source_loops::{ChangeTriggerStreams, poll_loop},
    system_protocol_clients::{
        inotify_directory_changes::{WatchTarget, changes},
        sysfs_attribute_reads::FileReadError,
        sysfs_cgroup_memory::{cgroup2_root, read_cgroup_memory},
    },
};

const CONTAINER_POLL_PERIOD: Duration = Duration::from_secs(5);
pub const DEFAULT_LXC_PATH: &str = "/var/lib/lxc";
const PAYLOAD_CGROUP_PREFIX: &str = "lxc.payload.";
const CONFIG_FILE_NAME: &str = "config";
const ADDRESS_KEY_SUFFIX: &str = ".ipv4.address";
const EXCLUDED_CONTAINERS: [&str; 1] = ["waydroid"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LxcContainer {
    pub listing: LxcContainerListing,
    pub memory_in_use: ContainerMemoryUse,
    pub configured_addresses: Vec<String>,
    pub config_path: LxcConfigFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LxcConfigFile {
    InLxcPath(PathBuf),
    OutsideLxcPath,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LxcProbe {
    pub running_count: usize,
    pub configured_count: usize,
}

#[derive(Debug, Clone, Hash)]
pub struct LxcProbeSource;

impl Source for LxcProbeSource {
    type Value = LxcProbe;
    type SourceError = FileReadError;

    const NAME: &'static str = "LXC presence";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<LxcProbe, Self::SourceError>> + Send + 'static {
        changes(
            [Path::new(DEFAULT_LXC_PATH).to_path_buf()]
                .into_iter()
                .chain(cgroup2_root())
                .map(WatchTarget::EntriesOf)
                .collect(),
        )
        .triggered_rereads(|| ready(Ok(counted_lxc_containers(Path::new(DEFAULT_LXC_PATH)))))
        .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

fn counted_lxc_containers(lxc_path: &Path) -> LxcProbe {
    LxcProbe {
        running_count: running_payload_cgroups()
            .keys()
            .filter(|container_name| !EXCLUDED_CONTAINERS.contains(&container_name.as_str()))
            .count(),
        configured_count: configured_container_directories(lxc_path)
            .keys()
            .filter(|container_name| !EXCLUDED_CONTAINERS.contains(&container_name.as_str()))
            .count(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LxcContainerListing {
    pub container_name: String,
    pub run_state: ContainerRunState,
}

#[derive(Debug, Clone, Hash)]
pub struct LxcContainerListingsSource;

impl Source for LxcContainerListingsSource {
    type Value = Vec<LxcContainerListing>;
    type SourceError = FileReadError;

    const NAME: &'static str = "LXC container names";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for LxcContainerListingsSource {
    const POLL_PERIOD: Duration = CONTAINER_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<Vec<LxcContainerListing>, Self::SourceError> {
        blocking_poll(move || Ok(named_lxc_containers(Path::new(DEFAULT_LXC_PATH)))).await
    }
}

fn named_lxc_containers(lxc_path: &Path) -> Vec<LxcContainerListing> {
    let running_cgroups = running_payload_cgroups();
    let config_paths = configured_container_directories(lxc_path);
    running_cgroups
        .keys()
        .chain(config_paths.keys())
        .filter(|container_name| !EXCLUDED_CONTAINERS.contains(&container_name.as_str()))
        .cloned()
        .collect::<BTreeSet<String>>()
        .into_iter()
        .map(|container_name| LxcContainerListing {
            run_state: if running_cgroups.contains_key(&container_name) {
                ContainerRunState::Running
            } else {
                ContainerRunState::Stopped
            },
            container_name,
        })
        .collect()
}

#[derive(Debug, Clone, Hash)]
pub struct LxcContainersSource;

impl Source for LxcContainersSource {
    type Value = Vec<LxcContainer>;
    type SourceError = FileReadError;

    const NAME: &'static str = "LXC containers";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for LxcContainersSource {
    const POLL_PERIOD: Duration = CONTAINER_POLL_PERIOD;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<Vec<LxcContainer>, Self::SourceError> {
        blocking_poll(move || Ok(listed_containers(Path::new(DEFAULT_LXC_PATH)))).await
    }
}

fn configured_addresses_in(config_text: &str) -> Vec<String> {
    config_text
        .lines()
        .filter_map(|config_line| config_line.split_once('='))
        .filter(|(config_key, _)| config_key.trim().ends_with(ADDRESS_KEY_SUFFIX))
        .map(|(_, config_value)| config_value.trim().to_owned())
        .collect()
}

fn running_payload_cgroups() -> BTreeMap<String, PathBuf> {
    let Some(cgroup_root) = cgroup2_root() else {
        return BTreeMap::new();
    };
    fs::read_dir(&cgroup_root)
        .into_iter()
        .flatten()
        .filter_map(|listed_entry| {
            listed_entry
                .inspect_err(|list_failure| {
                    tracing::debug!(cgroup_root = %cgroup_root.display(), error = %list_failure, "lxc: listing failed");
                })
                .ok()
        })
        .filter_map(|entry| {
            let directory_name = utf8_directory_name(&entry)?;
            let container_name = directory_name.strip_prefix(PAYLOAD_CGROUP_PREFIX)?;
            Some((container_name.to_owned(), entry.path()))
        })
        .collect()
}

fn configured_container_directories(lxc_path: &Path) -> BTreeMap<String, PathBuf> {
    fs::read_dir(lxc_path)
        .into_iter()
        .flatten()
        .filter_map(|listed_entry| {
            listed_entry
                .inspect_err(|list_failure| {
                    tracing::debug!(lxc_path = %lxc_path.display(), error = %list_failure, "lxc: listing failed");
                })
                .ok()
        })
        .filter(|entry| entry.path().join(CONFIG_FILE_NAME).is_file())
        .filter_map(|entry| {
            Some((
                utf8_directory_name(&entry)?,
                entry.path().join(CONFIG_FILE_NAME),
            ))
        })
        .collect()
}

fn listed_containers(lxc_path: &Path) -> Vec<LxcContainer> {
    let mut running_cgroups = running_payload_cgroups();
    let mut config_paths = configured_container_directories(lxc_path);
    let container_names: Vec<String> = running_cgroups
        .keys()
        .chain(config_paths.keys())
        .filter(|container_name| !EXCLUDED_CONTAINERS.contains(&container_name.as_str()))
        .cloned()
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect();
    container_names
        .into_iter()
        .map(|container_name| {
            let payload_cgroup = running_cgroups.remove(&container_name);
            let config_path = config_paths.remove(&container_name);
            LxcContainer {
                listing: LxcContainerListing {
                    run_state: match &payload_cgroup {
                        Some(_) => ContainerRunState::Running,
                        None => ContainerRunState::Stopped,
                    },
                    container_name,
                },
                memory_in_use: payload_cgroup
                    .as_deref()
                    .and_then(read_cgroup_memory)
                    .map(|sample| sample.current)
                    .map_or(
                        ContainerMemoryUse::Unaccounted,
                        ContainerMemoryUse::Measured,
                    ),
                configured_addresses: config_path
                    .as_deref()
                    .and_then(|config_path| {
                        fs::read_to_string(config_path)
                            .inspect_err(|read_failure| {
                                tracing::debug!(config_path = %config_path.display(), error = %read_failure, "lxc: reading failed");
                            })
                            .ok()
                    })
                    .map(|config_text| configured_addresses_in(&config_text))
                    .unwrap_or_default(),
                config_path: config_path
                    .map_or(LxcConfigFile::OutsideLxcPath, LxcConfigFile::InLxcPath),
            }
        })
        .collect()
}

fn utf8_directory_name(entry: &DirEntry) -> Option<String> {
    entry
        .file_name()
        .into_string()
        .inspect_err(|non_utf8_name| {
            tracing::warn!(non_utf8_name = %non_utf8_name.display(), "lxc: skipping directory with a non-utf-8 name");
        })
        .ok()
}
