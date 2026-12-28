use std::{
    collections::{BTreeMap, HashMap},
    ffi::OsStr,
    iter::successors,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::Duration,
};

use procfs::process::{MountInfo, Process};
use rustix::fs::{FileType, stat};
use serde::{Deserialize, Serialize};
use udev::{Device, DeviceType};

use crate::{
    PolledSource, Source,
    blocking_background_work::blocking_poll,
    host_machine_identity::udev_hardware_identity::HardwareText,
    system_protocol_clients::{
        sysfs_attribute_reads::{FileReadError, list_dir},
        udev_device_attributes::DeviceAttributes,
    },
};

pub mod mount_compression_options;

use futures::Stream;
use mount_compression_options::Compression;

use crate::{ReadCadence, source_loops::poll_loop};

const BLOCK_FILESYSTEM_DISCOVERY_POLLING: Duration = Duration::from_secs(60);

const BLOCK_SUBSYSTEM: &str = "block";
const MULTI_DEVICE_SEPARATOR: char = ':';
const VIRTUAL_BLOCK_PREFIXES: [&str; 3] = ["loop", "ram", "zram"];
const ROOT_MOUNT_POINT: &str = "/";
const SATA_TRANSLATION_VENDOR: &str = "ATA";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FilesystemMount {
    pub fs_type: String,
    pub mount_points: Vec<PathBuf>,
    pub devices: Vec<KernelDevice>,
    pub compression: Compression,
}

impl FilesystemMount {
    #[must_use]
    pub fn primary_mount_point(&self) -> &Path {
        self.mount_points
            .first()
            .map_or(Path::new(ROOT_MOUNT_POINT), PathBuf::as_path)
    }

    #[must_use]
    pub fn mount_role(&self) -> MountRole {
        if self
            .mount_points
            .iter()
            .any(|mount_point| mount_point == Path::new(ROOT_MOUNT_POINT))
        {
            MountRole::Root
        } else {
            MountRole::Secondary
        }
    }

    #[must_use]
    pub fn whole_disks(&self) -> Vec<KernelDevice> {
        let mut disks: Vec<KernelDevice> =
            self.devices.iter().map(KernelDevice::whole_disk).collect();
        disks.sort();
        disks.dedup();
        disks
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockFilesystemDiscovery {
    pub filesystems: Vec<FilesystemMount>,
    pub drive_models: BTreeMap<KernelDevice, String>,
}

#[derive(Debug, Clone, Hash)]
pub struct BlockFilesystemDiscoverySource;

impl Source for BlockFilesystemDiscoverySource {
    type Value = BlockFilesystemDiscovery;
    type SourceError = FileReadError;

    const NAME: &'static str = "Mounted filesystems";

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

impl PolledSource for BlockFilesystemDiscoverySource {
    const POLL_PERIOD: Duration = BLOCK_FILESYSTEM_DISCOVERY_POLLING;

    type PollState = ();

    async fn poll(
        &self,
        _poll_state: &mut (),
    ) -> Result<BlockFilesystemDiscovery, Self::SourceError> {
        blocking_poll(BlockFilesystemDiscovery::read_mountinfo).await
    }
}

impl BlockFilesystemDiscovery {
    pub fn read_mountinfo() -> Result<Self, FileReadError> {
        let mounts = Process::myself().and_then(|process| process.mountinfo())?;
        let filesystems = group_block_mounts(
            mounts.into_iter().filter_map(MountEntry::sourced),
            KernelDevice::backing,
        );
        let drive_models = filesystems
            .iter()
            .flat_map(FilesystemMount::whole_disks)
            .fold(BTreeMap::new(), |mut models_by_disk, disk| {
                if let Some(model) = disk.drive_model() {
                    models_by_disk.insert(disk, model);
                }
                models_by_disk
            });
        Ok(BlockFilesystemDiscovery {
            filesystems,
            drive_models,
        })
    }

    #[must_use]
    pub fn whole_disks(&self) -> Vec<KernelDevice> {
        let mut disks: Vec<KernelDevice> = self
            .filesystems
            .iter()
            .flat_map(FilesystemMount::whole_disks)
            .collect();
        disks.sort();
        disks.dedup();
        disks
    }

    #[must_use]
    pub fn root_disks(&self) -> Vec<KernelDevice> {
        self.filesystems
            .iter()
            .filter(|filesystem| filesystem.mount_role() == MountRole::Root)
            .flat_map(FilesystemMount::whole_disks)
            .collect()
    }
}

struct MountEntry {
    mount_point: PathBuf,
    fs_type: String,
    source: String,
    options: HashMap<String, Option<String>>,
}

impl MountEntry {
    fn sourced(mount: MountInfo) -> Option<Self> {
        Some(MountEntry {
            mount_point: unescape_mountinfo_octal(&mount.mount_point),
            fs_type: mount.fs_type,
            source: mount.mount_source?,
            options: mount.super_options,
        })
    }
}

fn unescape_mountinfo_octal(escaped: &Path) -> PathBuf {
    let escaped = escaped.as_os_str().as_bytes();
    let mut unescaped = Vec::with_capacity(escaped.len());
    let mut position = 0;
    while position < escaped.len() {
        let octal_digits = escaped.get(position + 1..position + 4).filter(|digits| {
            escaped[position] == b'\\' && digits.iter().all(|digit| (b'0'..=b'7').contains(digit))
        });
        if let Some(digits) = octal_digits {
            let byte = digits
                .iter()
                .fold(0u32, |value, digit| value * 8 + u32::from(digit - b'0'));
            unescaped.push(u8::try_from(byte).unwrap_or_else(|oversized_escape| {
                tracing::warn!(escape = format!("{byte:o}"), error = %oversized_escape, "mounts: octal escape is not a byte");
                b'?'
            }));
            position += 4;
        } else {
            unescaped.push(escaped[position]);
            position += 1;
        }
    }
    PathBuf::from(OsStr::from_bytes(&unescaped))
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FilesystemIdentity {
    fs_type: String,
    devices: Vec<KernelDevice>,
}

struct BlockMount {
    identity: FilesystemIdentity,
    mount_point: PathBuf,
    compression: Compression,
}

impl MountEntry {
    fn block_backed(
        self,
        resolve_device: impl Fn(&str) -> Option<KernelDevice>,
    ) -> Option<BlockMount> {
        let mut devices: Vec<KernelDevice> = self
            .source
            .split(MULTI_DEVICE_SEPARATOR)
            .map(resolve_device)
            .collect::<Option<_>>()?;
        let backed_by_virtual_device = devices.iter().any(|device| {
            VIRTUAL_BLOCK_PREFIXES
                .iter()
                .any(|prefix| device.name.starts_with(prefix))
        });
        if devices.is_empty() || backed_by_virtual_device {
            return None;
        }
        devices.sort();
        Some(BlockMount {
            identity: FilesystemIdentity {
                fs_type: self.fs_type,
                devices,
            },
            mount_point: self.mount_point,
            compression: Compression::from(&self.options),
        })
    }
}

fn group_block_mounts(
    entries: impl IntoIterator<Item = MountEntry>,
    resolve_device: impl Fn(&str) -> Option<KernelDevice>,
) -> Vec<FilesystemMount> {
    let by_identity = entries
        .into_iter()
        .filter_map(|entry| entry.block_backed(&resolve_device))
        .fold(BTreeMap::new(), |mut by_identity, mount| {
            by_identity
                .entry(mount.identity.clone())
                .or_insert_with(|| FilesystemMount {
                    fs_type: mount.identity.fs_type,
                    mount_points: Vec::new(),
                    devices: mount.identity.devices,
                    compression: mount.compression,
                })
                .mount_points
                .push(mount.mount_point);
            by_identity
        });
    let mut filesystems: Vec<FilesystemMount> = by_identity
        .into_values()
        .map(FilesystemMount::with_shortest_mount_point_first)
        .collect();
    filesystems.sort_by(|first, second| {
        first
            .primary_mount_point()
            .cmp(second.primary_mount_point())
    });
    filesystems
}

impl FilesystemMount {
    fn with_shortest_mount_point_first(mut self) -> Self {
        self.mount_points.sort_by(|first, second| {
            first
                .as_os_str()
                .len()
                .cmp(&second.as_os_str().len())
                .then_with(|| first.cmp(second))
        });
        self.mount_points.dedup();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct KernelDevice {
    pub name: String,
}

impl KernelDevice {
    fn backing(mount_source: &str) -> Option<Self> {
        if !Path::new(mount_source).is_absolute() {
            return None;
        }
        let source_status = stat(mount_source)
            .inspect_err(|stat_failure| {
                tracing::debug!(%mount_source, error = %stat_failure, "mounts: cannot stat mount source");
            })
            .ok()?;
        if FileType::from_raw_mode(source_status.st_mode) != FileType::BlockDevice {
            return None;
        }
        let device = Device::from_devnum(DeviceType::Block, source_status.st_rdev)
            .inspect_err(|lookup_failure| {
                tracing::debug!(%mount_source, error = %lookup_failure, "mounts: block device not found");
            })
            .ok()?;
        Some(KernelDevice {
            name: device.sysname().to_str()?.to_owned(),
        })
    }

    #[must_use]
    pub fn device(&self) -> Option<Device> {
        Device::from_subsystem_sysname(BLOCK_SUBSYSTEM.to_owned(), self.name.clone())
            .inspect_err(|lookup_failure| {
                tracing::debug!(device = %self.name, error = %lookup_failure, "mounts: block device not found");
            })
            .ok()
    }

    fn drive_model(&self) -> Option<String> {
        let controller = self.device()?.parent()?;
        let HardwareText::Reported(model) = controller.hardware_text("model") else {
            return None;
        };
        match controller.hardware_text("vendor") {
            HardwareText::Reported(vendor) if vendor != SATA_TRANSLATION_VENDOR => {
                Some(format!("{vendor} {model}"))
            }
            HardwareText::Reported(_) | HardwareText::Unreported => Some(model),
        }
    }

    #[must_use]
    pub fn whole_disk(&self) -> Self {
        let lowest = successors(Some(self.clone()), Self::first_slave)
            .last()
            .unwrap_or_else(|| self.clone());
        lowest.partition_parent().unwrap_or(lowest)
    }

    fn first_slave(&self) -> Option<Self> {
        let mut slaves = list_dir(self.device()?.syspath().join("slaves"));
        slaves.sort();
        Some(KernelDevice {
            name: slaves.first()?.file_name()?.to_str()?.to_owned(),
        })
    }

    fn partition_parent(&self) -> Option<Self> {
        let device = self.device()?;
        if device
            .devtype()
            .is_none_or(|devtype| devtype != "partition")
        {
            return None;
        }
        Some(KernelDevice {
            name: device.parent()?.sysname().to_str()?.to_owned(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MountRole {
    Root,
    Secondary,
}

#[cfg(test)]
mod block_mount_tests;
