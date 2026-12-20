use std::{path::Path, time::Duration};

use bytesize::ByteSize;
use futures::{Stream, StreamExt, TryFutureExt, TryStreamExt, stream};
use udev::Device;
use zbus::{Connection, OwnedObjectPath, proxy, proxy::CacheProperties};

use super::{
    DeviceStorage, KIO_DAEMON_SERVICE, MtpReadPath, PortableDeviceReadError, PortableMediaDevice,
    PortableMediaDevices,
};
use crate::{
    host_machine_identity::udev_hardware_identity::HardwareText,
    system_protocol_clients::{
        dbus_change_signals::{change_triggers, properties_changed_rule},
        udev_device_attributes::DeviceAttributes,
    },
};

const KMTP_STORAGE_INTERFACE: &str = "org.kde.kmtp.Storage";
const SOLID_UDEV_PREFIX: &str = "/org/kde/solid/udev";
const BUS_READS_IN_FLIGHT: usize = 4;
const UNLOCK_RECHECK: Duration = Duration::from_secs(10);

#[proxy(
    interface = "org.kde.kmtp.Daemon",
    default_service = "org.kde.kiod6",
    default_path = "/modules/kmtpd"
)]
trait KmtpDaemon {
    #[zbus(name = "listDevices")]
    fn list_devices(&self) -> zbus::Result<Vec<OwnedObjectPath>>;

    #[zbus(signal, name = "devicesChanged")]
    fn devices_changed(&self) -> zbus::Result<()>;
}

#[proxy(interface = "org.kde.kmtp.Device", default_service = "org.kde.kiod6")]
trait KmtpDevice {
    #[zbus(name = "listStorages")]
    fn list_storages(&self) -> zbus::Result<Vec<OwnedObjectPath>>;

    #[zbus(property, name = "friendlyName")]
    fn friendly_name(&self) -> zbus::Result<String>;

    #[zbus(property, name = "udi")]
    fn udi(&self) -> zbus::Result<String>;
}

#[proxy(interface = "org.kde.kmtp.Storage", default_service = "org.kde.kiod6")]
trait KmtpStorage {
    #[zbus(property, name = "description")]
    fn description(&self) -> zbus::Result<String>;

    #[zbus(property, name = "maxCapacity")]
    fn max_capacity(&self) -> zbus::Result<u64>;

    #[zbus(property, name = "freeSpaceInBytes")]
    fn free_space_in_bytes(&self) -> zbus::Result<u64>;
}

pub(super) fn daemon_triggers(
    session: Connection,
) -> impl Stream<Item = Result<(), PortableDeviceReadError>> + Send + 'static {
    async move {
        let signal_connection = session;
        daemon_change_triggers(signal_connection).await
    }
    .try_flatten_stream()
    .map(|trigger| trigger.map_err(PortableDeviceReadError::from))
}

async fn daemon_change_triggers(
    session: Connection,
) -> zbus::Result<impl Stream<Item = zbus::Result<()>> + Send> {
    let storage_changes = change_triggers(
        &session,
        [properties_changed_rule(
            KIO_DAEMON_SERVICE,
            KMTP_STORAGE_INTERFACE,
        )?],
    )
    .await?;
    let device_changes = KmtpDaemonProxy::new(&session)
        .await?
        .receive_devices_changed()
        .await?
        .map(|_| Ok(()));
    Ok(stream::select(storage_changes, device_changes))
}

pub(super) async fn read_daemon_devices(
    session: Connection,
) -> Result<PortableMediaDevices, PortableDeviceReadError> {
    let daemon = KmtpDaemonProxy::builder(&session)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let devices = stream::iter(daemon.list_devices().await?)
        .map(|device_path| read_daemon_device(&session, device_path))
        .buffered(BUS_READS_IN_FLIGHT)
        .try_collect()
        .await?;
    Ok(PortableMediaDevices {
        unlock_recheck: UNLOCK_RECHECK,
        devices,
    })
}

async fn read_daemon_device(
    session: &Connection,
    device_path: OwnedObjectPath,
) -> zbus::Result<PortableMediaDevice> {
    let device = KmtpDeviceProxy::builder(session)
        .path(device_path)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let name = device.friendly_name().await?;
    let udi = device.udi().await?;
    let storages: Vec<DeviceStorage> = stream::iter(device.list_storages().await?)
        .map(|storage_path| read_daemon_storage(session, storage_path))
        .buffered(BUS_READS_IN_FLIGHT)
        .try_collect()
        .await?;
    let instance_key = match udi.strip_prefix(SOLID_UDEV_PREFIX).map(|sysfs_device| {
        Device::from_syspath(Path::new(sysfs_device))
            .inspect_err(|lookup_failure| {
                tracing::debug!(%sysfs_device, error = %lookup_failure, "mtp: usb device not found");
            })
            .ok()
            .map_or(HardwareText::Unreported, |device| {
                device.hardware_text("serial")
            })
    }) {
        Some(HardwareText::Reported(usb_serial)) => usb_serial,
        Some(HardwareText::Unreported) | None => name.clone(),
    };
    Ok(PortableMediaDevice {
        instance_key,
        name,
        read_path: MtpReadPath::KdeKioDaemon,
        storage_access: storages.into(),
    })
}

async fn read_daemon_storage(
    session: &Connection,
    storage_path: OwnedObjectPath,
) -> zbus::Result<DeviceStorage> {
    let storage = KmtpStorageProxy::builder(session)
        .path(storage_path)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    Ok(DeviceStorage {
        description: storage.description().await?,
        capacity: ByteSize::b(storage.max_capacity().await?),
        free: ByteSize::b(storage.free_space_in_bytes().await?),
    })
}
