use std::{path::Path, time::Duration};

use bytesize::ByteSize;
use futures::{Stream, StreamExt, TryStreamExt, stream};
use zbus::{Connection, proxy, proxy::CacheProperties, zvariant::OwnedObjectPath};

use super::{
    DeviceStorage, KIO_DAEMON_SERVICE, MtpReadPath, PortableDeviceReadError, PortableMediaDevice,
    PortableMediaDevices,
};
use crate::{
    SnapshotFetch,
    delivery_cadence_drivers::PeriodicPolling,
    host_machine_identity::udev_hardware_identity::{HardwareText, sysfs_attribute},
    system_protocol_clients::{
        dbus_change_signals::{change_triggers, properties_changed_rule, signal_rule},
        protocol_peer_reconnects::subscribed,
    },
};

const KMTP_DAEMON_INTERFACE: &str = "org.kde.kmtp.Daemon";
const KMTP_STORAGE_INTERFACE: &str = "org.kde.kmtp.Storage";
const SOLID_UDEV_PREFIX: &str = "/org/kde/solid/udev";
const BUS_READS_IN_FLIGHT: usize = 4;
const UNLOCK_RECHECK: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(10));

#[proxy(
    interface = "org.kde.kmtp.Daemon",
    default_service = "org.kde.kiod6",
    default_path = "/modules/kmtpd",
    gen_blocking = false
)]
trait KmtpDaemon {
    #[zbus(name = "listDevices")]
    fn list_devices(&self) -> zbus::Result<Vec<OwnedObjectPath>>;
}

#[proxy(
    interface = "org.kde.kmtp.Device",
    default_service = "org.kde.kiod6",
    gen_blocking = false
)]
trait KmtpDevice {
    #[zbus(name = "listStorages")]
    fn list_storages(&self) -> zbus::Result<Vec<OwnedObjectPath>>;

    #[zbus(property, name = "friendlyName")]
    fn friendly_name(&self) -> zbus::Result<String>;

    #[zbus(property, name = "udi")]
    fn udi(&self) -> zbus::Result<String>;
}

#[proxy(
    interface = "org.kde.kmtp.Storage",
    default_service = "org.kde.kiod6",
    gen_blocking = false
)]
trait KmtpStorage {
    #[zbus(property, name = "description")]
    fn description(&self) -> zbus::Result<String>;

    #[zbus(property, name = "maxCapacity")]
    fn max_capacity(&self) -> zbus::Result<u64>;

    #[zbus(property, name = "freeSpaceInBytes")]
    fn free_space_in_bytes(&self) -> zbus::Result<u64>;
}

pub(super) fn deliveries(
    session: Connection,
) -> impl Stream<Item = SnapshotFetch<PortableMediaDevices>> + Send {
    let read_connection = session.clone();
    UNLOCK_RECHECK.triggered_deliveries(
        subscribed(session, |signal_connection| async move {
            daemon_change_triggers(signal_connection).await
        }),
        move || read_daemon_devices(read_connection.clone()),
    )
}

async fn daemon_change_triggers(
    session: Connection,
) -> zbus::Result<impl Stream<Item = zbus::Result<()>> + Send> {
    change_triggers(
        &session,
        [
            signal_rule(KIO_DAEMON_SERVICE, KMTP_DAEMON_INTERFACE, "devicesChanged")?,
            properties_changed_rule(KIO_DAEMON_SERVICE, KMTP_STORAGE_INTERFACE)?,
        ],
    )
    .await
}

async fn read_daemon_devices(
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
        .path(device_path)?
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
    let instance_key = match udi
        .strip_prefix(SOLID_UDEV_PREFIX)
        .map(|sysfs_device| sysfs_attribute(Path::new(sysfs_device).join("serial")))
    {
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
        .path(storage_path)?
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    Ok(DeviceStorage {
        description: storage.description().await?,
        capacity: ByteSize::b(storage.max_capacity().await?),
        free: ByteSize::b(storage.free_space_in_bytes().await?),
    })
}
