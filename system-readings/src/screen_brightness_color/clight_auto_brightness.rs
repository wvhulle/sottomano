use std::{env, path::PathBuf};

use futures::{Stream, StreamExt, TryFutureExt};
use zbus::{proxy, proxy::CacheProperties};

use crate::{
    ReadCadence, Source,
    backing_service_availability::Availability,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{
        dbus_desktop_buses::{BusReadError, SessionBus, SystemBus, name_owned},
        inotify_directory_changes::{WatchTarget, changes},
    },
};

const CLIGHT_SERVICE: &str = "org.clight.clight";

#[proxy(
    interface = "org.clight.clight.Conf.Backlight",
    default_service = "org.clight.clight",
    default_path = "/org/clight/clight/Conf/Backlight"
)]
pub trait ConfBacklight {
    #[zbus(property)]
    fn no_auto_calib(&self) -> zbus::Result<bool>;
    #[zbus(property)]
    fn set_no_auto_calib(&self, value: bool) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.clight.clight",
    default_service = "org.clight.clight",
    default_path = "/org/clight/clight"
)]
pub trait ClightDaemon {
    fn capture(&self, reset_timer: bool, capture_only: bool) -> zbus::Result<()>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutoBrightness {
    pub calibration: BrightnessCalibration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrightnessCalibration {
    FromWebcam,
    Fixed,
}

impl BrightnessCalibration {
    #[must_use]
    pub const fn flipped(self) -> Self {
        match self {
            BrightnessCalibration::FromWebcam => BrightnessCalibration::Fixed,
            BrightnessCalibration::Fixed => BrightnessCalibration::FromWebcam,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct AutoBrightnessSource {
    pub session_bus: SessionBus,
    pub system_bus: SystemBus,
}

impl Source for AutoBrightnessSource {
    type Value = AutoBrightness;
    type SourceError = BusReadError;

    const NAME: &'static str = "Auto-brightness";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let session_bus = self.session_bus.clone();
        name_owned(session_bus.connection.clone(), CLIGHT_SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<AutoBrightness, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        let session_bus = session_bus.clone();
        calibration_changes(session_bus).try_flatten_stream().fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn calibration_changes(
    session_bus: SessionBus,
) -> Result<impl Stream<Item = Result<AutoBrightness, BusReadError>> + Send, BusReadError> {
    let conf = ConfBacklightProxy::builder(&session_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let config_written = changes(config_file().map(WatchTarget::File).into_iter().collect());
    Ok(config_written.triggered_rereads(move || {
        let conf = conf.clone();
        async move {
            Ok(AutoBrightness {
                calibration: if conf.no_auto_calib().await? {
                    BrightnessCalibration::Fixed
                } else {
                    BrightnessCalibration::FromWebcam
                },
            })
        }
    }))
}

pub fn config_file() -> Option<PathBuf> {
    let config_home = env::var_os("XDG_CONFIG_HOME")
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .or_else(|| env::home_dir().map(|home| home.join(".config")))?;
    Some(config_home.join("clight.conf"))
}

pub async fn current_calibration(
    session_bus: &SessionBus,
) -> Result<BrightnessCalibration, BusReadError> {
    let conf_backlight = ConfBacklightProxy::builder(&session_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let no_auto_calibration = conf_backlight.no_auto_calib().await?;
    Ok(if no_auto_calibration {
        BrightnessCalibration::Fixed
    } else {
        BrightnessCalibration::FromWebcam
    })
}
