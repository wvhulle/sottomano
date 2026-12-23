use std::{path::PathBuf, time::Duration};

use bytesize::ByteSize;
use futures::Stream;
use rustix::fs::statvfs;

use super::{
    bcachefs_filesystem_space::{BcachefsDeviceSpace, BcachefsFilesystem},
    block_filesystem_mounts::{FilesystemMount, KernelDevice},
};
use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    source_loops::poll_loop,
    system_protocol_clients::{
        sysfs_attribute_reads::{FileReadError, KernelReportError},
        udev_device_attributes::DeviceAttributes,
    },
};

const DISK_SPACE_OCCUPANCY_POLLING: Duration = Duration::from_secs(60);

const SECTOR_BYTES: u64 = 512;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DiskSpaceOccupancySource {
    pub disk: KernelDevice,
    pub filesystems: Vec<FilesystemMount>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilesystemShare {
    pub mount_point: PathBuf,
    pub fs_type: String,
    pub used_on_disk: ByteSize,
    pub bcachefs_members: Vec<BcachefsDeviceSpace>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiskSpaceOccupancy {
    pub disk: String,
    pub capacity: ByteSize,
    pub filesystem_shares: Vec<FilesystemShare>,
}

impl DiskSpaceOccupancy {
    #[must_use]
    pub fn used(&self) -> ByteSize {
        ByteSize::b(
            self.filesystem_shares
                .iter()
                .map(|share| share.used_on_disk.as_u64())
                .sum(),
        )
    }

    #[must_use]
    #[expect(
        clippy::disallowed_methods,
        reason = "filesystem shares are rounded estimates, so their sum can pass the disk capacity"
    )]
    pub fn free(&self) -> ByteSize {
        ByteSize::b(self.capacity.as_u64().saturating_sub(self.used().as_u64()))
    }

    #[must_use]
    pub fn used_pct(&self) -> i64 {
        if self.capacity == ByteSize::default() {
            return 0;
        }
        ((self.used().as_u64() as f64 * 100.0) / self.capacity.as_u64() as f64)
            .round()
            .min(100.0) as i64
    }
}

impl Source for DiskSpaceOccupancySource {
    type Value = DiskSpaceOccupancy;
    type SourceError = FileReadError;

    const NAME: &'static str = "Disk space";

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

impl PolledSource for DiskSpaceOccupancySource {
    const POLL_PERIOD: Duration = DISK_SPACE_OCCUPANCY_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<DiskSpaceOccupancy, Self::SourceError> {
        let source = self.clone();
        blocking_poll(move || read_disk_occupancy(&source)).await
    }
}

fn read_disk_occupancy(
    source: &DiskSpaceOccupancySource,
) -> Result<DiskSpaceOccupancy, FileReadError> {
    Ok(DiskSpaceOccupancy {
        disk: source.disk.name.clone(),
        capacity: block_device_size(&source.disk)?,
        filesystem_shares: source
            .filesystems
            .iter()
            .filter(|filesystem| filesystem.whole_disks().contains(&source.disk))
            .map(|filesystem| filesystem_share_on_disk(filesystem, &source.disk))
            .collect::<Result<_, _>>()?,
    })
}

fn filesystem_share_on_disk(
    filesystem: &FilesystemMount,
    disk: &KernelDevice,
) -> Result<FilesystemShare, FileReadError> {
    let (used_on_disk, bcachefs_members) = match filesystem.fs_type.as_str() {
        "bcachefs" => {
            let members = bcachefs_members_on_disk(filesystem, disk)?;
            (used_by_members(&members)?, members)
        }
        _ => (proportional_used_on_disk(filesystem, disk)?, Vec::new()),
    };
    Ok(FilesystemShare {
        mount_point: filesystem.primary_mount_point().to_path_buf(),
        fs_type: filesystem.fs_type.clone(),
        used_on_disk,
        bcachefs_members,
    })
}

fn bcachefs_members_on_disk(
    filesystem: &FilesystemMount,
    disk: &KernelDevice,
) -> Result<Vec<BcachefsDeviceSpace>, FileReadError> {
    let space = BcachefsFilesystem::containing(&filesystem.devices)?.space()?;
    Ok(space
        .devices
        .into_iter()
        .filter(|member| {
            &KernelDevice {
                name: member.partition.clone(),
            }
            .whole_disk()
                == disk
        })
        .collect())
}

fn used_by_members(members: &[BcachefsDeviceSpace]) -> Result<ByteSize, FileReadError> {
    members
        .iter()
        .map(|member| {
            member
                .capacity
                .as_u64()
                .checked_sub(member.free.as_u64())
                .ok_or_else(|| {
                    FileReadError::Unparsable(format!(
                        "bcachefs member {} reports more free space than capacity",
                        member.partition
                    ))
                })
        })
        .sum::<Result<u64, FileReadError>>()
        .map(ByteSize::b)
}

fn proportional_used_on_disk(
    filesystem: &FilesystemMount,
    disk: &KernelDevice,
) -> Result<ByteSize, FileReadError> {
    let mount_point = filesystem.primary_mount_point();
    let stat = statvfs(mount_point).map_err(|errno| FileReadError::Statvfs {
        mount_point: mount_point.display().to_string(),
        errno: errno.raw_os_error(),
    })?;
    let used = stat
        .f_blocks
        .checked_sub(stat.f_bfree)
        .expect("statvfs reports no more free blocks than blocks")
        * stat.f_frsize;
    let device_sizes = filesystem
        .devices
        .iter()
        .map(|device| Ok((device.whole_disk() == *disk, block_device_size(device)?)))
        .collect::<Result<Vec<_>, FileReadError>>()?;
    let total_size: u64 = device_sizes.iter().map(|(_, size)| size.as_u64()).sum();
    let size_on_disk: u64 = device_sizes
        .iter()
        .filter(|(on_disk, _)| *on_disk)
        .map(|(_, size)| size.as_u64())
        .sum();
    if total_size == 0 {
        return Ok(ByteSize::default());
    }
    Ok(ByteSize::b(
        (used as f64 * size_on_disk as f64 / total_size as f64).round() as u64,
    ))
}

fn block_device_size(device: &KernelDevice) -> Result<ByteSize, FileReadError> {
    let sectors: u64 = device
        .device()
        .ok_or(KernelReportError::BlockDeviceAbsent)?
        .parsed_attribute("size")
        .ok_or(KernelReportError::BlockSizeUnreported)?;
    Ok(ByteSize::b(sectors * SECTOR_BYTES))
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilesystemShares {
    pub shares: Vec<FilesystemShare>,
}

impl From<&DiskSpaceOccupancy> for FilesystemShares {
    fn from(occupancy: &DiskSpaceOccupancy) -> Self {
        FilesystemShares {
            shares: occupancy.filesystem_shares.clone(),
        }
    }
}
