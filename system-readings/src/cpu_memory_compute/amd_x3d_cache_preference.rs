use std::{fmt, path::PathBuf, str::FromStr};

use futures::{Stream, StreamExt, TryStreamExt, stream};

use crate::{
    SnapshotFetch, SnapshotSource,
    backing_service_availability::{Availability, AvailabilityStreams},
    blocking_background_work::blocking_poll,
    delivery_cadence_drivers::DeliveryCadence,
    system_protocol_clients::sysfs_attribute_reads::{FileReadError, list_dir, read_trimmed},
};

pub const X3D_VCACHE_DRIVER: &str = "/sys/bus/platform/drivers/amd_x3d_vcache";
const MODE_FILE: &str = "amd_x3d_mode";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum X3dCachePreference {
    Cache,
    Frequency,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownX3dMode {
    pub mode_name: String,
}

impl fmt::Display for UnknownX3dMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "unknown X3D mode {}", self.mode_name)
    }
}

impl FromStr for X3dCachePreference {
    type Err = UnknownX3dMode;

    fn from_str(mode: &str) -> Result<Self, UnknownX3dMode> {
        match mode {
            "cache" => Ok(X3dCachePreference::Cache),
            "frequency" => Ok(X3dCachePreference::Frequency),
            _ => Err(UnknownX3dMode {
                mode_name: mode.to_owned(),
            }),
        }
    }
}

impl X3dCachePreference {
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            X3dCachePreference::Cache => "cache",
            X3dCachePreference::Frequency => "frequency",
        }
    }

    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            X3dCachePreference::Cache => X3dCachePreference::Frequency,
            X3dCachePreference::Frequency => X3dCachePreference::Cache,
        }
    }

    #[must_use]
    pub fn mode_file() -> Option<PathBuf> {
        list_dir(X3D_VCACHE_DRIVER)
            .into_iter()
            .map(|device| device.join(MODE_FILE))
            .find(|mode| mode.exists())
    }

    fn read() -> Result<Self, FileReadError> {
        let mode_file = Self::mode_file()
            .ok_or_else(|| FileReadError::Unreadable(X3D_VCACHE_DRIVER.to_owned()))?;
        let mode = read_trimmed(&mode_file)
            .ok_or_else(|| FileReadError::Unreadable(mode_file.display().to_string()))?;
        mode.parse().map_err(|_| FileReadError::Unparsable(mode))
    }
}

impl SnapshotSource for X3dCachePreference {
    type Error = FileReadError;
    type StreamInputs = ();

    const NAME: &'static str = "X3D scheduling preference";

    fn snapshot_stream((): ()) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        let exposed = async {
            match Self::mode_file() {
                Some(_) => Availability::Available,
                None => Availability::Unavailable,
            }
        };
        stream::once(exposed).while_available(
            || stream::once(blocking_poll(Self::read)),
            || Err(FileReadError::Missing("X3D cache mode file")),
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::SingleRead
    }
}
