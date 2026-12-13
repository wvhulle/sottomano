use std::{env, path::PathBuf};

use futures::{Stream, StreamExt};
use zbus::{Connection, proxy, proxy::CacheProperties};

use crate::{
    PushedSource, Source,
    backing_service_availability::Availability,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{
        dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
        inotify_directory_changes::{WatchTarget, changes},
        peer_subscription::subscribed,
    },
};

const CLIGHT_SERVICE: &str = "org.clight.clight";

#[proxy(
    interface = "org.clight.clight.Conf.Backlight",
    default_service = "org.clight.clight",
    default_path = "/org/clight/clight/Conf/Backlight",
    gen_blocking = false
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
    default_path = "/org/clight/clight",
    gen_blocking = false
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

impl Source for AutoBrightness {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Auto-brightness";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let session_bus: SessionBus = inputs.clone();
        name_owned(session_bus.connection.clone(), CLIGHT_SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }
}

impl PushedSource for AutoBrightness {
    fn pushed_values(
        inputs: Self::SourceInputs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        let session_bus: SessionBus = inputs;
        let session_bus = session_bus.clone();
        subscribed(session_bus, calibration_changes)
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

pub async fn current_calibration() -> Result<BrightnessCalibration, BusReadError> {
    let session = Connection::session().await?;
    let conf_backlight = ConfBacklightProxy::builder(&session)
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
