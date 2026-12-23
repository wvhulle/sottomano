use std::{
    collections::HashMap,
    env, fs, io,
    path::{Path, PathBuf},
};

use futures::{Stream, StreamExt};
use procfs::{ProcError, process::Process};
use serde::Deserialize;
use sottomano_system_ids::ProcessId;

use crate::{
    ReadCadence, Source,
    blocking_background_work::blocking_poll,
    container_runtime_facts::{ContainerMemoryUse, ContainerStartTime},
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure, ExitWatchedReading},
    system_protocol_clients::{
        inotify_directory_changes::{WatchTarget, changes},
        sysfs_attribute_reads::FileReadError,
        sysfs_cgroup_memory::unit_memory_of_process,
    },
};

const RUNTIME_DIRECTORY_VARIABLE: &str = "XDG_RUNTIME_DIR";
const INSTANCES_DIRECTORY: &str = ".flatpak";
const INFO_FILE_NAME: &str = "info";
const PID_FILE_NAME: &str = "pid";
const BWRAP_INFO_FILE_NAME: &str = "bwrapinfo.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatpakProbe {
    pub running_count: usize,
}

#[derive(Debug, Clone, Hash)]
pub struct FlatpakProbeSource;

impl Source for FlatpakProbeSource {
    type Value = FlatpakProbe;
    type SourceError = FileReadError;

    const NAME: &'static str = "Flatpak instance presence";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<FlatpakProbe, Self::SourceError>> + Send + 'static {
        flatpak_instance_changes()
            .exit_or_triggered_rereads(|| {
                blocking_poll(|| {
                    let sandboxes = live_sandboxes()?;
                    Ok(ExitWatchedReading {
                        sample: FlatpakProbe {
                            running_count: sandboxes.len(),
                        },
                        live_processes: sandbox_processes(&sandboxes),
                    })
                })
            })
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

fn flatpak_instance_changes() -> impl Stream<Item = Result<(), ChangeWatchFailure>> + Send {
    changes(
        flatpak_instances_directory()
            .map(WatchTarget::EntriesOf)
            .into_iter()
            .collect(),
    )
}

fn flatpak_instances_directory() -> Option<PathBuf> {
    env::var_os(RUNTIME_DIRECTORY_VARIABLE)
        .map(|runtime_directory| PathBuf::from(runtime_directory).join(INSTANCES_DIRECTORY))
}

struct LiveSandbox {
    listing: FlatpakSandboxListing,
    instance_info: InstanceInfo,
    sandbox_pid: ProcessId,
    sandbox_directory: PathBuf,
}

fn sandbox_processes(sandboxes: &[LiveSandbox]) -> Vec<ProcessId> {
    sandboxes
        .iter()
        .map(|sandbox| sandbox.sandbox_pid)
        .collect()
}

fn live_sandboxes() -> Result<Vec<LiveSandbox>, FileReadError> {
    let instances_directory = flatpak_instances_directory()
        .ok_or_else(|| FileReadError::Unreadable(RUNTIME_DIRECTORY_VARIABLE.to_owned()))?;
    let mut sandboxes: Vec<LiveSandbox> = fs::read_dir(&instances_directory)
        .into_iter()
        .flatten()
        .filter_map(|listed_entry| {
            listed_entry
                .inspect_err(|list_failure| {
                    tracing::debug!(instances_directory = %instances_directory.display(), error = %list_failure, "flatpak sandboxes: listing failed");
                })
                .ok()
        })
        .filter_map(|entry| {
            let sandbox_directory = entry.path();
            let info_path = sandbox_directory.join(INFO_FILE_NAME);
            let info_text = fs::read_to_string(&info_path)
                .inspect_err(|read_failure| {
                    tracing::debug!(info_path = %info_path.display(), error = %read_failure, "flatpak sandboxes: reading failed");
                })
                .ok()?;
            let instance_info = parsed_instance_info(&info_text)?;
            let sandbox_pid = sandbox_pid_in(&sandbox_directory)?;
            match Process::try_from(sandbox_pid) {
                Ok(_) => {}
                Err(ProcError::NotFound(_)) => return None,
                Err(open_failure) => {
                    tracing::debug!(%sandbox_pid, error = %open_failure, "flatpak sandboxes: sandbox process unreadable");
                    return None;
                }
            }
            let instance_id = entry
                .file_name()
                .into_string()
                .inspect_err(|non_utf8_name| {
                    tracing::warn!(non_utf8_name = %non_utf8_name.display(), "flatpak: skipping instance directory with a non-utf-8 name");
                })
                .ok()?;
            Some(LiveSandbox {
                listing: FlatpakSandboxListing {
                    instance_id,
                    application_id: instance_info.application_id.clone(),
                },
                instance_info,
                sandbox_pid,
                sandbox_directory,
            })
        })
        .collect();
    sandboxes.sort_by(|first, second| first.listing.cmp(&second.listing));
    Ok(sandboxes)
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct FlatpakSandboxListing {
    pub application_id: String,
    pub instance_id: String,
}

#[derive(Debug, Clone, Hash)]
pub struct FlatpakSandboxListingsSource;

impl Source for FlatpakSandboxListingsSource {
    type Value = Vec<FlatpakSandboxListing>;
    type SourceError = FileReadError;

    const NAME: &'static str = "Flatpak app ids";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Vec<FlatpakSandboxListing>, Self::SourceError>> + Send + 'static
    {
        flatpak_instance_changes()
            .exit_or_triggered_rereads(|| {
                blocking_poll(|| {
                    let sandboxes = live_sandboxes()?;
                    Ok(ExitWatchedReading {
                        live_processes: sandbox_processes(&sandboxes),
                        sample: sandboxes
                            .into_iter()
                            .map(|sandbox| sandbox.listing)
                            .collect(),
                    })
                })
            })
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatpakSandbox {
    pub listing: FlatpakSandboxListing,
    pub runtime_reference: FlatpakRuntime,
    pub branch: FlatpakBranch,
    pub sandbox_pid: ProcessId,
    pub started_at: ContainerStartTime,
    pub memory_in_use: ContainerMemoryUse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlatpakRuntime {
    Reference(String),
    Unstated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlatpakBranch {
    Named(String),
    Unstated,
}

#[derive(Debug, Clone, Hash)]
pub struct FlatpakSandboxesSource;

impl Source for FlatpakSandboxesSource {
    type Value = Vec<FlatpakSandbox>;
    type SourceError = FileReadError;

    const NAME: &'static str = "Flatpak sandboxes";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Vec<FlatpakSandbox>, Self::SourceError>> + Send + 'static {
        flatpak_instance_changes()
            .exit_or_triggered_rereads(|| {
                blocking_poll(|| {
                    let sandboxes = live_sandboxes()?;
                    Ok(ExitWatchedReading {
                        live_processes: sandbox_processes(&sandboxes),
                        sample: sandboxes.into_iter().map(FlatpakSandbox::from).collect(),
                    })
                })
            })
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

impl From<LiveSandbox> for FlatpakSandbox {
    fn from(sandbox: LiveSandbox) -> Self {
        FlatpakSandbox {
            started_at: fs::metadata(&sandbox.sandbox_directory)
                .and_then(|metadata| metadata.modified())
                .inspect_err(|stat_failure| {
                    tracing::debug!(sandbox_directory = %sandbox.sandbox_directory.display(), error = %stat_failure, "flatpak sandboxes: start time unknown");
                })
                .ok()
                .map_or(
                    ContainerStartTime::Unrecorded,
                    ContainerStartTime::StartedAt,
                ),
            memory_in_use: unit_memory_of_process(sandbox.sandbox_pid).map_or(
                ContainerMemoryUse::Unaccounted,
                ContainerMemoryUse::Measured,
            ),
            listing: sandbox.listing,
            runtime_reference: sandbox.instance_info.runtime_reference,
            branch: sandbox.instance_info.branch,
            sandbox_pid: sandbox.sandbox_pid,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct InstanceInfo {
    application_id: String,
    runtime_reference: FlatpakRuntime,
    branch: FlatpakBranch,
}

fn parsed_instance_info(info_text: &str) -> Option<InstanceInfo> {
    let mut current_section = "";
    let mut info_values: HashMap<(&str, &str), &str> = HashMap::new();
    for info_line in info_text.lines().map(str::trim) {
        if let Some(section_name) = info_line
            .strip_prefix('[')
            .and_then(|bracketed| bracketed.strip_suffix(']'))
        {
            current_section = section_name;
            continue;
        }
        let Some((info_key, info_value)) = info_line.split_once('=') else {
            continue;
        };
        info_values.insert((current_section, info_key.trim()), info_value.trim());
    }
    let info_value = |section_name: &str, info_key: &str| {
        info_values
            .get(&(section_name, info_key))
            .map(|info_value| (*info_value).to_owned())
    };
    Some(InstanceInfo {
        application_id: info_value("Application", "name")?,
        runtime_reference: info_value("Application", "runtime")
            .map_or(FlatpakRuntime::Unstated, FlatpakRuntime::Reference),
        branch: info_value("Instance", "branch")
            .map_or(FlatpakBranch::Unstated, FlatpakBranch::Named),
    })
}

#[derive(Deserialize)]
struct BubblewrapInfo {
    #[serde(rename = "child-pid")]
    child_pid: ProcessId,
}

fn sandbox_pid_in(instance_directory: &Path) -> Option<ProcessId> {
    let pid_path = instance_directory.join(PID_FILE_NAME);
    let bwrap_info_path = instance_directory.join(BWRAP_INFO_FILE_NAME);
    let recorded_pid = match fs::read_to_string(&pid_path) {
        Ok(pid_text) => pid_text
            .trim()
            .parse()
            .inspect_err(|parse_failure| {
                tracing::warn!(pid_path = %pid_path.display(), error = %parse_failure, "flatpak sandboxes: holds no pid");
            })
            .ok(),
        Err(read_failure) if read_failure.kind() == io::ErrorKind::NotFound => None,
        Err(read_failure) => {
            tracing::debug!(pid_path = %pid_path.display(), error = %read_failure, "flatpak sandboxes: reading failed");
            None
        }
    };
    recorded_pid.or_else(|| {
        let bwrap_info_text = fs::read_to_string(&bwrap_info_path)
            .inspect_err(|read_failure| {
                tracing::debug!(bwrap_info_path = %bwrap_info_path.display(), error = %read_failure, "flatpak sandboxes: reading failed");
            })
            .ok()?;
        serde_json::from_str::<BubblewrapInfo>(&bwrap_info_text)
            .inspect_err(|parse_failure| {
                tracing::warn!(bwrap_info_path = %bwrap_info_path.display(), error = %parse_failure, "flatpak sandboxes: bwrapinfo is malformed");
            })
            .ok()
            .map(|bwrap_info| bwrap_info.child_pid)
    })
}
