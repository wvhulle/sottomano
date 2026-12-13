use std::time::Duration;

use futures::future::Either;

use crate::{BackoffSource, PushPolledSource, SourcePresence};
mod direct_usb_devices;
mod kmtpd_daemon_devices;
mod mtp_device_failures;

use bytesize::ByteSize;
use futures::{Stream, StreamExt};
use futures_rx::RxExt;

pub use self::mtp_device_failures::MtpDeviceFailure;
use crate::{
    Source,
    backing_service_availability::Availability,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
};

const KIO_DAEMON_SERVICE: &str = "org.kde.kiod6";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortableMediaDevices {
    pub unlock_recheck: Duration,
    pub devices: Vec<PortableMediaDevice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortableMediaDevice {
    pub instance_key: String,
    pub name: String,
    pub read_path: MtpReadPath,
    pub storage_access: DeviceStorageAccess,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtpReadPath {
    KdeKioDaemon,
    DirectUsb,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceStorageAccess {
    Locked,
    HeldByAnotherProgram,
    Unlocked(Vec<DeviceStorage>),
}

impl From<Vec<DeviceStorage>> for DeviceStorageAccess {
    fn from(storages: Vec<DeviceStorage>) -> Self {
        if storages.is_empty() {
            DeviceStorageAccess::Locked
        } else {
            DeviceStorageAccess::Unlocked(storages)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceStorage {
    pub description: String,
    pub capacity: ByteSize,
    pub free: ByteSize,
}

impl DeviceStorage {
    #[must_use]
    pub fn used(&self) -> ByteSize {
        self.capacity - self.free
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

#[derive(Debug, Clone, thiserror::Error)]
pub enum PortableDeviceReadError {
    #[error(transparent)]
    Bus(#[from] BusReadError),
    #[error(transparent)]
    Usb(#[from] MtpDeviceFailure),
}

impl From<mtp_rs::Error> for PortableDeviceReadError {
    fn from(device_error: mtp_rs::Error) -> Self {
        PortableDeviceReadError::Usb(MtpDeviceFailure::from(device_error))
    }
}

impl From<zbus::Error> for PortableDeviceReadError {
    fn from(error: zbus::Error) -> Self {
        PortableDeviceReadError::Bus(BusReadError::from(error))
    }
}

impl Source for PortableMediaDevices {
    type SourceError = PortableDeviceReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Portable devices";
}

impl PushPolledSource for PortableMediaDevices {
    type PollState = ();

    fn change_triggers(
        session_bus: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let session = session_bus.connection.clone();
        name_owned(session.clone(), KIO_DAEMON_SERVICE)
            .distinct_until_changed()
            .switch_map(move |availability| match availability {
                Availability::Available => {
                    Either::Left(kmtpd_daemon_devices::daemon_triggers(session.clone()))
                }
                Availability::Unavailable => Either::Right(direct_usb_devices::hotplug_triggers()),
            })
    }

    async fn poll(
        session_bus: &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        let session = session_bus.connection.clone();
        let daemon_presence = Box::pin(name_owned(session.clone(), KIO_DAEMON_SERVICE))
            .next()
            .await;
        match daemon_presence {
            Some(Availability::Available) => {
                kmtpd_daemon_devices::read_daemon_devices(session).await
            }
            Some(Availability::Unavailable) | None => direct_usb_devices::read_usb_devices().await,
        }
    }

    fn poll_period(&self) -> Duration {
        self.unlock_recheck
    }
}

impl BackoffSource for PortableMediaDevices {
    const RETRY_DELAY: Duration = Duration::from_secs(10);
}

impl From<PortableDeviceReadError> for SourcePresence {
    fn from(_failure: PortableDeviceReadError) -> Self {
        SourcePresence::Present
    }
}
