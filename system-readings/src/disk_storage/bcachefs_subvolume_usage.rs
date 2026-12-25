use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use bytesize::ByteSize;
use futures::Stream;
use rustix::fs::statvfs;
use serde::Deserialize;
use sottomano_app_integration::finished_commands::successful_stdout;

use super::{block_filesystem_mounts::FilesystemMount, mounted_filesystem_usage::MountAccess};
use crate::{
    PolledSource, ReadCadence, Source, blocking_background_work::blocking_poll,
    source_loops::poll_loop, system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const BCACHEFS_SUBVOLUME_USAGE_POLLING: Duration = Duration::from_secs(60);

const BCACHEFS_PROGRAM: &str = "bcachefs";
const SECTOR_BYTES: u64 = 512;
const INTERIOR_NODE_SUBVOLUME: u32 = 0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BcachefsSubvolumeUsage {
    pub subvolumes: Vec<BcachefsSubvolume>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BcachefsSubvolume {
    pub path: PathBuf,
    pub used: ByteSize,
    pub only_in_snapshots: ByteSize,
    pub snapshot_count: usize,
    pub mounts: Vec<SubvolumeMount>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubvolumeMount {
    pub mount_point: PathBuf,
    pub access: MountAccess,
}

#[derive(Debug, Clone, Hash)]
pub struct BcachefsSubvolumeUsageSource {
    pub filesystem_mount: FilesystemMount,
}

impl Source for BcachefsSubvolumeUsageSource {
    type Value = BcachefsSubvolumeUsage;
    type SourceError = FileReadError;

    const NAME: &'static str = "Subvolumes";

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

impl PolledSource for BcachefsSubvolumeUsageSource {
    const POLL_PERIOD: Duration = BCACHEFS_SUBVOLUME_USAGE_POLLING;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<BcachefsSubvolumeUsage, Self::SourceError> {
        let mount = self.filesystem_mount.clone();
        blocking_poll(move || read_subvolume_usage(&mount)).await
    }
}

fn read_subvolume_usage(mount: &FilesystemMount) -> Result<BcachefsSubvolumeUsage, FileReadError> {
    let mounted_trees = mount
        .mount_points
        .iter()
        .map(|mount_point| MountedSnapshotTree::read(mount_point))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(merge_mounted_trees(mounted_trees))
}

fn merge_mounted_trees(
    mounted_trees: impl IntoIterator<Item = MountedSnapshotTree>,
) -> BcachefsSubvolumeUsage {
    let by_subvolume = mounted_trees.into_iter().fold(
        BTreeMap::new(),
        |mut by_subvolume: BTreeMap<u32, BcachefsSubvolume>, mounted| {
            by_subvolume
                .entry(mounted.tree.query_root.subvol)
                .or_insert_with(|| {
                    mounted
                        .tree
                        .subvolume_mounted_at(&mounted.mount.mount_point)
                })
                .mounts
                .push(mounted.mount);
            by_subvolume
        },
    );
    let mut subvolumes: Vec<BcachefsSubvolume> = by_subvolume.into_values().collect();
    subvolumes.sort_by(|first, second| {
        second
            .used
            .cmp(&first.used)
            .then_with(|| first.path.cmp(&second.path))
    });
    BcachefsSubvolumeUsage { subvolumes }
}

struct MountedSnapshotTree {
    mount: SubvolumeMount,
    tree: SnapshotTreeListing,
}

impl MountedSnapshotTree {
    fn read(mount_point: &Path) -> Result<Self, FileReadError> {
        let mount_point_text = mount_point
            .to_str()
            .ok_or_else(|| FileReadError::Unparsable(mount_point.display().to_string()))?;
        let listing = successful_stdout(
            BCACHEFS_PROGRAM,
            Command::new(BCACHEFS_PROGRAM)
                .args(["subvolume", "list-snapshots", "--json", mount_point_text])
                .output(),
        )?;
        let tree = serde_json::from_str(&listing).map_err(|_| {
            FileReadError::Unparsable(format!("{BCACHEFS_PROGRAM} output for {mount_point_text}"))
        })?;
        Ok(MountedSnapshotTree {
            mount: SubvolumeMount {
                mount_point: mount_point.to_path_buf(),
                access: mount_access(mount_point)?,
            },
            tree,
        })
    }
}

fn mount_access(mount_point: &Path) -> Result<MountAccess, FileReadError> {
    let stat = statvfs(mount_point).map_err(|errno| FileReadError::Statvfs {
        mount_point: mount_point.display().to_string(),
        errno: errno.raw_os_error(),
    })?;
    Ok(MountAccess::from(stat.f_flag))
}

#[derive(Deserialize)]
struct SnapshotTreeListing {
    query_root: SnapshotTreeRoot,
    nodes: Vec<SnapshotTreeNode>,
}

#[derive(Deserialize)]
struct SnapshotTreeRoot {
    subvol: u32,
    path: Option<PathBuf>,
}

#[derive(Deserialize)]
struct SnapshotTreeNode {
    subvol: u32,
    sectors: u64,
}

impl SnapshotTreeListing {
    fn subvolume_mounted_at(&self, mount_point: &Path) -> BcachefsSubvolume {
        let snapshot_nodes = || {
            self.nodes.iter().filter(|node| {
                node.subvol != INTERIOR_NODE_SUBVOLUME && node.subvol != self.query_root.subvol
            })
        };
        BcachefsSubvolume {
            path: self
                .query_root
                .path
                .clone()
                .unwrap_or_else(|| mount_point.to_path_buf()),
            used: sectors_to_size(self.nodes.iter()),
            only_in_snapshots: sectors_to_size(snapshot_nodes()),
            snapshot_count: snapshot_nodes().count(),
            mounts: Vec::new(),
        }
    }
}

fn sectors_to_size<'tree>(nodes: impl Iterator<Item = &'tree SnapshotTreeNode>) -> ByteSize {
    ByteSize::b(nodes.map(|node| node.sectors).sum::<u64>() * SECTOR_BYTES)
}
