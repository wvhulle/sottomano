use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, DirEntry},
    future::ready,
    path::{Path, PathBuf},
    time::Duration,
};

use futures::Stream;

use crate::{
    SnapshotFetch, SnapshotSource,
    container_family_snapshots::{FamilyDetails, FamilyListings},
    container_run_state::ContainerRunState,
    container_runtime_facts::ContainerMemoryUse,
    delivery_cadence_drivers::{
        ChangeTriggerStreams, DeliveryCadence, PeriodicPolling, live_push_deliveries,
    },
    system_protocol_clients::{
        inotify_directory_changes::{WatchTarget, changes},
        sysfs_attribute_reads::FileReadError,
        sysfs_cgroup_memory::{CGROUP_ROOT, read_cgroup_memory},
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

impl SnapshotSource for LxcProbe {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "LXC presence";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        live_push_deliveries((), |()| {
            ready(Ok(changes(vec![
                WatchTarget::EntriesOf(Path::new(DEFAULT_LXC_PATH).to_path_buf()),
                WatchTarget::EntriesOf(Path::new(CGROUP_ROOT).to_path_buf()),
            ])
            .triggered_rereads(|| {
                ready(Ok(counted_lxc_containers(
                    Path::new(DEFAULT_LXC_PATH),
                    Path::new(CGROUP_ROOT),
                )))
            })))
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
    }
}

fn counted_lxc_containers(lxc_path: &Path, cgroup_root: &Path) -> LxcProbe {
    LxcProbe {
        running_count: running_payload_cgroups(cgroup_root)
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

impl SnapshotSource for FamilyListings<LxcContainerListing> {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "LXC container names";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        PeriodicPolling::every(CONTAINER_POLL_PERIOD).blocking_poll_deliveries(|| {
            Ok(named_lxc_containers(
                Path::new(DEFAULT_LXC_PATH),
                Path::new(CGROUP_ROOT),
            ))
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(PeriodicPolling::every(CONTAINER_POLL_PERIOD))
    }
}

fn named_lxc_containers(
    lxc_path: &Path,
    cgroup_root: &Path,
) -> FamilyListings<LxcContainerListing> {
    let running_cgroups = running_payload_cgroups(cgroup_root);
    let config_paths = configured_container_directories(lxc_path);
    let listings = running_cgroups
        .keys()
        .chain(config_paths.keys())
        .filter(|container_name| !EXCLUDED_CONTAINERS.contains(&container_name.as_str()))
        .cloned()
        .collect::<BTreeSet<String>>()
        .into_iter()
        .map(|container_name| LxcContainerListing {
            run_state: payload_run_state(running_cgroups.get(&container_name)),
            container_name,
        })
        .collect();
    FamilyListings { listings }
}

impl SnapshotSource for FamilyDetails<LxcContainer> {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "LXC containers";

    fn snapshot_stream((): Self::StreamInputs) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        PeriodicPolling::every(CONTAINER_POLL_PERIOD).blocking_poll_deliveries(|| {
            Ok(listed_containers(
                Path::new(DEFAULT_LXC_PATH),
                Path::new(CGROUP_ROOT),
            ))
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(PeriodicPolling::every(CONTAINER_POLL_PERIOD))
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

fn running_payload_cgroups(cgroup_root: &Path) -> BTreeMap<String, PathBuf> {
    fs::read_dir(cgroup_root)
        .into_iter()
        .flatten()
        .filter_map(|listed_entry| {
            listed_entry
                .inspect_err(|list_failure| {
                    tracing::debug!(
                        "lxc: listing {} failed: {list_failure}",
                        cgroup_root.display()
                    );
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
                    tracing::debug!("lxc: listing {} failed: {list_failure}", lxc_path.display());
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

fn listed_containers(lxc_path: &Path, cgroup_root: &Path) -> FamilyDetails<LxcContainer> {
    let mut running_cgroups = running_payload_cgroups(cgroup_root);
    let mut config_paths = configured_container_directories(lxc_path);
    let container_names: Vec<String> = running_cgroups
        .keys()
        .chain(config_paths.keys())
        .filter(|container_name| !EXCLUDED_CONTAINERS.contains(&container_name.as_str()))
        .cloned()
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect();
    let details = container_names
        .into_iter()
        .map(|container_name| {
            let payload_cgroup = running_cgroups.remove(&container_name);
            let config_path = config_paths.remove(&container_name);
            LxcContainer {
                listing: LxcContainerListing {
                    run_state: payload_run_state(payload_cgroup.as_ref()),
                    container_name,
                },
                memory_in_use: payload_cgroup
                    .as_deref()
                    .and_then(read_cgroup_memory)
                    .map(|sample| sample.current)
                    .into(),
                configured_addresses: config_path
                    .as_deref()
                    .and_then(|config_path| {
                        fs::read_to_string(config_path)
                            .inspect_err(|read_failure| {
                                tracing::debug!(
                                    "lxc: reading {} failed: {read_failure}",
                                    config_path.display()
                                );
                            })
                            .ok()
                    })
                    .map(|config_text| configured_addresses_in(&config_text))
                    .unwrap_or_default(),
                config_path: config_path
                    .map_or(LxcConfigFile::OutsideLxcPath, LxcConfigFile::InLxcPath),
            }
        })
        .collect();
    FamilyDetails { details }
}

fn payload_run_state(payload_cgroup: Option<&PathBuf>) -> ContainerRunState {
    match payload_cgroup {
        Some(_) => ContainerRunState::Running,
        None => ContainerRunState::Stopped,
    }
}

fn utf8_directory_name(entry: &DirEntry) -> Option<String> {
    entry
        .file_name()
        .into_string()
        .inspect_err(|non_utf8_name| {
            tracing::warn!(
                "lxc: skipping directory with a non-utf-8 name {}",
                non_utf8_name.display()
            );
        })
        .ok()
}
