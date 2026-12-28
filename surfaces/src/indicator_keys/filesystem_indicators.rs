use std::{
    fmt::{Display, Formatter, Result as FmtResult},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        bcachefs_subvolume_usage::BcachefsSubvolumeUsageSource,
        mounted_filesystem_usage::FilesystemUsageSource,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FilesystemIndicatorKey {
    FilesystemSpace,
    MountAccess,
    VolumeIdentity,
    InodeUsage,
    MetadataRoom,
    CompressionSetting,
    Ext4Errors,
    Ext4Writes,
    SubvolumeSpace { path: PathBuf },
    SubvolumeFailure,
    SnapshotDeletion,
}

impl Display for FilesystemIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            FilesystemIndicatorKey::FilesystemSpace => {
                formatter.write_str(FilesystemUsageSource::NAME)
            }
            FilesystemIndicatorKey::MountAccess => formatter.write_str("Mount"),
            FilesystemIndicatorKey::VolumeIdentity => formatter.write_str("Volume"),
            FilesystemIndicatorKey::InodeUsage => formatter.write_str("Inodes"),
            FilesystemIndicatorKey::MetadataRoom => formatter.write_str("Metadata room"),
            FilesystemIndicatorKey::CompressionSetting => formatter.write_str("Compression"),
            FilesystemIndicatorKey::Ext4Errors => formatter.write_str("Recorded errors"),
            FilesystemIndicatorKey::Ext4Writes => formatter.write_str("Writes"),
            FilesystemIndicatorKey::SubvolumeSpace { path } => path.display().fmt(formatter),
            FilesystemIndicatorKey::SubvolumeFailure => {
                formatter.write_str(BcachefsSubvolumeUsageSource::NAME)
            }
            FilesystemIndicatorKey::SnapshotDeletion => formatter.write_str("Snapshot deletion"),
        }
    }
}
