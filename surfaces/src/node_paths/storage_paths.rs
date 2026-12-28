use std::{convert::Infallible, path::PathBuf};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::KernelDevice;

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        child_identity::ChildIdentity, drive_indicators::DriveIndicatorKey,
        filesystem_indicators::FilesystemIndicatorKey,
        portable_device_indicators::PortableDeviceIndicatorKey,
    },
    menu_handles::menu_group_keys::StorageGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StorageIndicatorPath {
    Filesystem(PathBuf, FilesystemIndicatorKey),
    Drive(KernelDevice, DriveIndicatorKey),
    PortableDevice(String, PortableDeviceIndicatorKey),
}

impl From<&StorageIndicatorPath> for StorageGroupKey {
    fn from(path: &StorageIndicatorPath) -> Self {
        match path {
            StorageIndicatorPath::Filesystem(mount_point, _) => {
                StorageGroupKey::Filesystem(mount_point.clone())
            }
            StorageIndicatorPath::Drive(disk, _) => StorageGroupKey::Drive(disk.clone()),
            StorageIndicatorPath::PortableDevice(device, _) => {
                StorageGroupKey::PortableDevice(device.clone())
            }
        }
    }
}

impl<'path> From<&'path StorageIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path StorageIndicatorPath) -> Self {
        match path {
            StorageIndicatorPath::Filesystem(_, child) => child,
            StorageIndicatorPath::Drive(_, child) => child,
            StorageIndicatorPath::PortableDevice(_, child) => child,
        }
    }
}

impl From<PlacedChild<StorageGroupKey, Infallible>> for IndicatorPath {
    fn from(placed: PlacedChild<StorageGroupKey, Infallible>) -> Self {
        match placed.child {}
    }
}

impl From<PlacedChild<StorageGroupKey, FilesystemIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<StorageGroupKey, FilesystemIndicatorKey>) -> Self {
        let StorageGroupKey::Filesystem(mount_point) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Storage(StorageIndicatorPath::Filesystem(mount_point, placed.child))
    }
}

impl From<PlacedChild<StorageGroupKey, DriveIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<StorageGroupKey, DriveIndicatorKey>) -> Self {
        let StorageGroupKey::Drive(disk) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Storage(StorageIndicatorPath::Drive(disk, placed.child))
    }
}

impl From<PlacedChild<StorageGroupKey, PortableDeviceIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<StorageGroupKey, PortableDeviceIndicatorKey>) -> Self {
        let StorageGroupKey::PortableDevice(device) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Storage(StorageIndicatorPath::PortableDevice(device, placed.child))
    }
}
