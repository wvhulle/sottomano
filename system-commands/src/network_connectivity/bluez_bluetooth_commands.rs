use sottomano_system_readings::{
    network_connectivity::bluez_bluetooth::{BluezAdapterProxy, BluezDeviceProxy, read_bluetooth},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use zbus::{Connection, OwnedObjectPath, proxy::CacheProperties};

use crate::sink_write_errors::BusWriteError;

pub async fn toggle_adapter_power(
    system_bus: SystemBus,
    adapter: OwnedObjectPath,
) -> Result<(), BusWriteError> {
    let proxy = BluezAdapterProxy::builder(&system_bus.connection)
        .path(adapter)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let powered = proxy.powered().await?;
    Ok(proxy.set_powered(!powered).await?)
}

async fn disconnect_on(connection: &Connection, device: OwnedObjectPath) -> zbus::Result<()> {
    BluezDeviceProxy::builder(connection)
        .path(device)
        .cache_properties(CacheProperties::No)
        .build()
        .await?
        .disconnect()
        .await
}

pub async fn disconnect_bluetooth_device(
    system_bus: SystemBus,
    device: OwnedObjectPath,
) -> Result<(), BusWriteError> {
    Ok(disconnect_on(&system_bus.connection, device).await?)
}

pub async fn disconnect_bluetooth_address(
    system_bus: SystemBus,
    hardware_address: String,
) -> Result<(), BusWriteError> {
    let connection = system_bus.connection;
    let bluetooth = read_bluetooth(connection.clone()).await?;
    let Some(device) = bluetooth
        .connected_devices()
        .find(|device| device.address.eq_ignore_ascii_case(&hardware_address))
    else {
        return Ok(());
    };
    Ok(disconnect_on(&connection, device.object_path.clone()).await?)
}
