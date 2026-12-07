use std::{future::ready, time::Duration};

use bytesize::ByteSize;
use futures::{Stream, StreamExt, TryStreamExt, stream};
use mtp_rs::mtp::{MtpDevice, MtpDeviceInfo, watch_devices};

use super::{
    DeviceStorage, DeviceStorageAccess, MtpReadPath, PortableDeviceReadError, PortableMediaDevice,
    PortableMediaDevices,
};
use crate::{SnapshotFetch, delivery_cadence_drivers::PeriodicPolling};

const USB_SESSIONS_IN_FLIGHT: usize = 1;
const UNLOCK_RECHECK: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(15));

pub(super) fn deliveries() -> impl Stream<Item = SnapshotFetch<PortableMediaDevices>> + Send {
    UNLOCK_RECHECK.triggered_deliveries(hotplug_triggers(), read_usb_devices)
}

fn hotplug_triggers() -> impl Stream<Item = Result<(), PortableDeviceReadError>> + Send + 'static {
    stream::once(ready(watch_devices()))
        .map_ok(|device_watch| device_watch.map(|_| Ok::<(), mtp_rs::Error>(())))
        .try_flatten()
        .err_into()
}

async fn read_usb_devices() -> Result<PortableMediaDevices, PortableDeviceReadError> {
    let devices = stream::iter(MtpDevice::list_devices()?)
        .map(read_usb_device)
        .buffered(USB_SESSIONS_IN_FLIGHT)
        .try_collect()
        .await?;
    Ok(PortableMediaDevices {
        unlock_recheck: UNLOCK_RECHECK,
        devices,
    })
}

async fn read_usb_device(listed: MtpDeviceInfo) -> Result<PortableMediaDevice, mtp_rs::Error> {
    let descriptor_name = usb_descriptor_name(&listed);
    let instance_key = listed
        .serial_number
        .clone()
        .unwrap_or_else(|| descriptor_name.clone());
    let device = match MtpDevice::open_by_location(listed.location_id).await {
        Err(mtp_rs::Error::ExclusiveAccess) => {
            return Ok(PortableMediaDevice {
                instance_key,
                name: descriptor_name,
                read_path: MtpReadPath::DirectUsb,
                storage_access: DeviceStorageAccess::HeldByAnotherProgram,
            });
        }
        opened => opened?,
    };
    let session_identity = device.device_info();
    let name = format!(
        "{} {}",
        session_identity.manufacturer, session_identity.model
    );
    let storage_listing = device.storages().await;
    device.close().await?;
    let storages: Vec<DeviceStorage> = storage_listing?
        .iter()
        .map(|storage| {
            let storage_info = storage.info();
            DeviceStorage {
                description: storage_info.description.clone(),
                capacity: ByteSize::b(storage_info.total_capacity),
                free: ByteSize::b(storage_info.free_space),
            }
        })
        .collect();
    Ok(PortableMediaDevice {
        instance_key,
        name,
        read_path: MtpReadPath::DirectUsb,
        storage_access: storages.into(),
    })
}

fn usb_descriptor_name(listed: &MtpDeviceInfo) -> String {
    let descriptor_words: Vec<&str> = [&listed.manufacturer, &listed.product]
        .into_iter()
        .filter_map(Option::as_deref)
        .collect();
    if descriptor_words.is_empty() {
        return format!("{:04x}:{:04x}", listed.vendor_id, listed.product_id);
    }
    descriptor_words.join(" ")
}
