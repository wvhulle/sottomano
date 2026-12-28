use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        drive_temperature_health::DriveHealthSource,
        whole_disk_space_occupancy::DiskSpaceOccupancySource,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DriveIndicatorKey {
    DiskSpace,
    BcachefsMember { partition: String },
    DriveHealth,
    DiskReads,
    DiskWrites,
}

impl Display for DriveIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            DriveIndicatorKey::DiskSpace => DiskSpaceOccupancySource::NAME,
            DriveIndicatorKey::BcachefsMember { partition } => partition,
            DriveIndicatorKey::DriveHealth => DriveHealthSource::NAME,
            DriveIndicatorKey::DiskReads => "Disk reads",
            DriveIndicatorKey::DiskWrites => "Disk writes",
        })
    }
}
