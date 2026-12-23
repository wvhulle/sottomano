use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use bytesize::ByteSize;
use futures::Stream;
use procfs::process::Process;
use rustix::fs::makedev;
use sottomano_system_ids::{ProcessId, ProcessParent, UserId};
use udev::{Device, DeviceType};

use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    qemu_virtual_machines::procfs_qemu_processes::account_names_by_uid,
    source_loops::poll_loop,
    system_protocol_clients::{
        procfs_process_scan::{ProcessOwner, ScannedProcess, scan_processes},
        sysfs_attribute_reads::FileReadError,
        udev_device_attributes::DeviceAttributes,
    },
};

const APPTAINER_PROBE_POLLING: Duration = PROBE_POLL_PERIOD;

const CONTAINER_POLL_PERIOD: Duration = Duration::from_secs(5);
const PROBE_POLL_PERIOD: Duration = Duration::from_secs(30);
const RUNTIME_PARENT_TITLES: [&str; 2] = ["Apptainer runtime parent", "Singularity runtime parent"];
const RUNTIME_PARENT_COMMAND_NAMES: [&str; 2] = ["Apptainer runti", "Singularity run"];
const LOOP_DEVICE_PREFIX: &str = "loop";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApptainerProbe {
    pub running_count: usize,
}

#[derive(Debug, Clone, Hash)]
pub struct ApptainerProbeSource;

impl Source for ApptainerProbeSource {
    type Value = ApptainerProbe;
    type SourceError = FileReadError;

    const NAME: &'static str = "Apptainer presence";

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

impl PolledSource for ApptainerProbeSource {
    const POLL_PERIOD: Duration = APPTAINER_PROBE_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<ApptainerProbe, Self::SourceError> {
        blocking_poll(move || {
            Ok(ApptainerProbe {
                running_count: scan_processes(is_runtime_parent)?.matched_processes.len(),
            })
        })
        .await
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApptainerContainerListing {
    pub runtime_pid: ProcessId,
    pub container_name: String,
}

#[derive(Debug, Clone, Hash)]
pub struct ApptainerContainerListingsSource;

impl Source for ApptainerContainerListingsSource {
    type Value = Vec<ApptainerContainerListing>;
    type SourceError = FileReadError;

    const NAME: &'static str = "Apptainer container names";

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

impl PolledSource for ApptainerContainerListingsSource {
    const POLL_PERIOD: Duration = CONTAINER_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<Vec<ApptainerContainerListing>, Self::SourceError> {
        blocking_poll(named_runtime_parents).await
    }
}

fn named_runtime_parents() -> Result<Vec<ApptainerContainerListing>, FileReadError> {
    let process_scan = scan_processes(is_runtime_parent)?;
    let listings = process_scan
        .matched_processes
        .iter()
        .map(|runtime_parent| {
            let container_process = process_scan
                .all_processes
                .iter()
                .find(|scanned| scanned.parent == ProcessParent::Spawned(runtime_parent.pid));
            let image_file = container_process
                .map_or(ApptainerImage::NotLoopMounted, |container| {
                    loop_mounted_image(container.pid)
                });
            ApptainerContainerListing {
                runtime_pid: runtime_parent.pid,
                container_name: named_after_image(runtime_parent.pid, &image_file),
            }
        })
        .collect();
    Ok(listings)
}

fn named_after_image(runtime_pid: ProcessId, image_file: &ApptainerImage) -> String {
    match image_file {
        ApptainerImage::LoopMounted(image_path) => image_path.file_stem().map_or_else(
            || format!("container {runtime_pid}"),
            |image_stem| image_stem.display().to_string(),
        ),
        ApptainerImage::NotLoopMounted => format!("container {runtime_pid}"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApptainerImage {
    LoopMounted(PathBuf),
    NotLoopMounted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainedCommand {
    Running(String),
    Unobserved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContainerOwner {
    Account(String),
    UnnamedUid(UserId),
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApptainerContainer {
    pub listing: ApptainerContainerListing,
    pub runtime_title: String,
    pub image_file: ApptainerImage,
    pub running_command: ContainedCommand,
    pub owner: ContainerOwner,
    pub started_at: SystemTime,
    pub memory_in_use: ByteSize,
}

#[derive(Debug, Clone, Hash)]
pub struct ApptainerContainersSource;

impl Source for ApptainerContainersSource {
    type Value = Vec<ApptainerContainer>;
    type SourceError = FileReadError;

    const NAME: &'static str = "Apptainer containers";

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

impl PolledSource for ApptainerContainersSource {
    const POLL_PERIOD: Duration = CONTAINER_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<Vec<ApptainerContainer>, Self::SourceError> {
        blocking_poll(scanned_containers).await
    }
}

fn is_runtime_parent(scanned: &ScannedProcess) -> bool {
    let title_matches = scanned.command_line.first().is_some_and(|first_argument| {
        RUNTIME_PARENT_TITLES
            .iter()
            .any(|runtime_title| first_argument.starts_with(runtime_title))
    });
    title_matches
        || RUNTIME_PARENT_COMMAND_NAMES
            .iter()
            .any(|command_name| scanned.command_name.starts_with(command_name))
}

fn loop_mounted_image(container_pid: ProcessId) -> ApptainerImage {
    loop_backing_file(container_pid)
        .map_or(ApptainerImage::NotLoopMounted, ApptainerImage::LoopMounted)
}

fn loop_backing_file(container_pid: ProcessId) -> Option<PathBuf> {
    let mounts = Process::try_from(container_pid)
        .and_then(|container| container.mountinfo())
        .inspect_err(|mountinfo_failure| {
            tracing::debug!(%container_pid, error = %mountinfo_failure, "apptainer: reading mounts of pid failed");
        })
        .ok()?;
    mounts.into_iter().find_map(|mount| {
        let (major, minor) = mount.majmin.split_once(':')?;
        let device_number = makedev(
            major.parse().expect("mountinfo majors are decimal"),
            minor.parse().expect("mountinfo minors are decimal"),
        );
        let block_device = Device::from_devnum(DeviceType::Block, device_number)
            .inspect_err(|lookup_failure| {
                tracing::debug!(majmin = %mount.majmin, error = %lookup_failure, "apptainer: mount device not found");
            })
            .ok()?;
        block_device
            .sysname()
            .to_str()?
            .starts_with(LOOP_DEVICE_PREFIX)
            .then(|| block_device.attribute_text("loop/backing_file"))
            .flatten()
            .map(PathBuf::from)
    })
}

fn scanned_containers() -> Result<Vec<ApptainerContainer>, FileReadError> {
    let process_scan = scan_processes(is_runtime_parent)?;
    let account_names = if process_scan.matched_processes.is_empty() {
        HashMap::new()
    } else {
        account_names_by_uid()
    };
    let mut details: Vec<ApptainerContainer> = process_scan
        .matched_processes
        .iter()
        .map(|runtime_parent| {
            let container_process = process_scan
                .all_processes
                .iter()
                .find(|scanned| scanned.parent == ProcessParent::Spawned(runtime_parent.pid));
            let image_file = container_process
                .map_or(ApptainerImage::NotLoopMounted, |container| {
                    loop_mounted_image(container.pid)
                });
            ApptainerContainer {
                listing: ApptainerContainerListing {
                    runtime_pid: runtime_parent.pid,
                    container_name: named_after_image(runtime_parent.pid, &image_file),
                },
                runtime_title: runtime_parent
                    .command_line
                    .first()
                    .cloned()
                    .unwrap_or_else(|| runtime_parent.command_name.clone()),
                image_file,
                running_command: container_process
                    .map(|container| container.command_line.join(" "))
                    .filter(|running_command| !running_command.is_empty())
                    .map_or(ContainedCommand::Unobserved, ContainedCommand::Running),
                owner: match runtime_parent.owner {
                    ProcessOwner::User(owner_uid) => account_names.get(&owner_uid).cloned().map_or(
                        ContainerOwner::UnnamedUid(owner_uid),
                        ContainerOwner::Account,
                    ),
                    ProcessOwner::Unreadable => ContainerOwner::Unreadable,
                },
                started_at: runtime_parent.started_at,
                memory_in_use: process_scan
                    .process_table
                    .tree_totals(runtime_parent.pid)
                    .resident,
            }
        })
        .collect();
    details.sort_by(|first, second| {
        first
            .listing
            .container_name
            .cmp(&second.listing.container_name)
    });
    Ok(details)
}
