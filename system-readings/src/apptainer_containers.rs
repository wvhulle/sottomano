use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use bytesize::ByteSize;
use sottomano_ctl::system_ids::{ProcessId, ProcessParent, UserId};

use crate::{
    PolledSource, Source,
    blocking_background_work::blocking_poll,
    container_family_snapshots::{FamilyDetails, FamilyListings},
    qemu_virtual_machines::procfs_qemu_processes::account_names_by_uid,
    system_protocol_clients::{
        procfs_process_scan::{ProcessOwner, ScannedProcess, scan_processes},
        sysfs_attribute_reads::FileReadError,
    },
};

const APPTAINER_PROBE_POLLING: Duration = PROBE_POLL_PERIOD;

const CONTAINER_POLL_PERIOD: Duration = Duration::from_secs(5);
const PROBE_POLL_PERIOD: Duration = Duration::from_secs(30);
const RUNTIME_PARENT_TITLES: [&str; 2] = ["Apptainer runtime parent", "Singularity runtime parent"];
const RUNTIME_PARENT_COMMAND_NAMES: [&str; 2] = ["Apptainer runti", "Singularity run"];
const LOOP_DEVICE_PREFIX: &str = "/dev/loop";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApptainerProbe {
    pub running_count: usize,
}

impl Source for ApptainerProbe {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Apptainer presence";
}

impl PolledSource for ApptainerProbe {
    const POLL_PERIOD: Duration = APPTAINER_PROBE_POLLING;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(move || {
            Ok(ApptainerProbe {
                running_count: counted_runtime_parents(),
            })
        })
        .await
    }
}

fn counted_runtime_parents() -> usize {
    scan_processes(is_runtime_parent).map_or(0, |process_scan| process_scan.matched_processes.len())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApptainerContainerListing {
    pub runtime_pid: ProcessId,
    pub container_name: String,
}

impl Source for FamilyListings<ApptainerContainerListing> {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Apptainer container names";
}

impl PolledSource for FamilyListings<ApptainerContainerListing> {
    const POLL_PERIOD: Duration = CONTAINER_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(named_runtime_parents).await
    }
}

fn named_runtime_parents() -> Result<FamilyListings<ApptainerContainerListing>, FileReadError> {
    let process_scan = scan_processes(is_runtime_parent)
        .ok_or_else(|| FileReadError::Unreadable("/proc".to_owned()))?;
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
    Ok(FamilyListings { listings })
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

impl Source for FamilyDetails<ApptainerContainer> {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Apptainer containers";
}

impl PolledSource for FamilyDetails<ApptainerContainer> {
    const POLL_PERIOD: Duration = CONTAINER_POLL_PERIOD;

    type PollState = ();

    async fn poll(
        (): &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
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

fn loop_device_backing_files(mountinfo_text: &str) -> impl Iterator<Item = &str> {
    mountinfo_text.lines().filter_map(|mount_line| {
        let (_, after_separator) = mount_line.split_once(" - ")?;
        let mount_source = after_separator.split_whitespace().nth(1)?;
        mount_source.strip_prefix(LOOP_DEVICE_PREFIX)
    })
}

fn loop_mounted_image(container_pid: ProcessId) -> ApptainerImage {
    loop_backing_file(container_pid)
        .map_or(ApptainerImage::NotLoopMounted, ApptainerImage::LoopMounted)
}

fn loop_backing_file(container_pid: ProcessId) -> Option<PathBuf> {
    let mountinfo_text = fs::read_to_string(format!("/proc/{container_pid}/mountinfo"))
        .inspect_err(|read_failure| {
            tracing::debug!(
                "apptainer: reading mounts of pid {container_pid} failed: {read_failure}"
            );
        })
        .ok()?;
    loop_device_backing_files(&mountinfo_text).find_map(|loop_number| {
        fs::read_to_string(format!("/sys/block/loop{loop_number}/loop/backing_file"))
            .inspect_err(|read_failure| {
                tracing::debug!(
                    "apptainer: backing file of loop{loop_number} unreadable: {read_failure}"
                );
            })
            .ok()
            .map(|backing_file| PathBuf::from(backing_file.trim()))
    })
}

fn scanned_containers() -> Result<FamilyDetails<ApptainerContainer>, FileReadError> {
    let process_scan = scan_processes(is_runtime_parent)
        .ok_or_else(|| FileReadError::Unreadable("/proc".to_owned()))?;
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
    Ok(FamilyDetails { details })
}
