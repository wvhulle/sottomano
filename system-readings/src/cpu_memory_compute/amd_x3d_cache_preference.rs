use std::{fmt, str::FromStr};

use futures::{Stream, StreamExt, stream};
use udev::{Device, Enumerator};

use crate::{
    ReadCadence, ReadOnceSource, Source,
    backing_service_availability::Availability,
    blocking_background_work::blocking_poll,
    source_loops::read_once_loop,
    system_protocol_clients::{
        sysfs_attribute_reads::{FileReadError, KernelReportError},
        udev_device_attributes::DeviceAttributes,
    },
};

const X3D_VCACHE_DRIVER: &str = "amd_x3d_vcache";
pub const MODE_ATTRIBUTE: &str = "amd_x3d_mode";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
    pub fn mode_device() -> Option<Device> {
        let vcache_devices = Enumerator::new().and_then(|mut enumerator| {
            enumerator.match_subsystem("platform")?;
            enumerator.match_property("DRIVER", X3D_VCACHE_DRIVER)?;
            Ok(enumerator.scan_devices()?.collect::<Vec<Device>>())
        });
        vcache_devices
            .inspect_err(|enumeration_failure| {
                tracing::debug!(error = %enumeration_failure, "x3d: cannot enumerate vcache devices");
            })
            .ok()?
            .into_iter()
            .find(|device| device.attribute_value(MODE_ATTRIBUTE).is_some())
    }

    fn read() -> Result<Self, FileReadError> {
        let mode_device = Self::mode_device().ok_or(KernelReportError::X3dCacheModeAbsent)?;
        let mode = mode_device
            .attribute_text(MODE_ATTRIBUTE)
            .ok_or(KernelReportError::X3dCacheModeAbsent)?;
        Ok(mode
            .parse()
            .map_err(|_| KernelReportError::X3dCacheModeUnknown)?)
    }
}

#[derive(Debug, Clone, Hash)]
pub struct X3dCachePreferenceSource;

impl Source for X3dCachePreferenceSource {
    type Value = X3dCachePreference;
    type SourceError = FileReadError;

    const NAME: &'static str = "X3D scheduling preference";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let exposed = async {
            match X3dCachePreference::mode_device() {
                Some(_) => Availability::Available,
                None => Availability::Unavailable,
            }
        };
        stream::once(exposed).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(FileReadError::Missing("X3D cache mode file")),
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        read_once_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::ReadOnce
    }
}

impl ReadOnceSource for X3dCachePreferenceSource {
    async fn read_once(&self) -> Result<X3dCachePreference, Self::SourceError> {
        blocking_poll(X3dCachePreference::read).await
    }
}
