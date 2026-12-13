use std::{fmt, path::PathBuf, str::FromStr};

use futures::{Stream, StreamExt, stream};

use crate::{
    ReadOnceSource, Source,
    backing_service_availability::Availability,
    blocking_background_work::blocking_poll,
    system_protocol_clients::sysfs_attribute_reads::{FileReadError, list_dir, read_trimmed},
};

pub const X3D_VCACHE_DRIVER: &str = "/sys/bus/platform/drivers/amd_x3d_vcache";
pub const MODE_FILE: &str = "amd_x3d_mode";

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

impl Source for X3dCachePreference {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "X3D scheduling preference";

    fn gate(
        (): &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let exposed = async {
            match Self::mode_file() {
                Some(_) => Availability::Available,
                None => Availability::Unavailable,
            }
        };
        stream::once(exposed).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(FileReadError::Missing("X3D cache mode file")),
        })
    }
}

impl ReadOnceSource for X3dCachePreference {
    async fn read_once((): &Self::SourceInputs) -> Result<Self, Self::SourceError> {
        blocking_poll(Self::read).await
    }
}
