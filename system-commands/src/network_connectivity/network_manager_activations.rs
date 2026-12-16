use sottomano_system_readings::{
    network_connectivity::network_manager_proxies::{self, DeviceInfo, NmConnectionSwitch},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use zbus::{Connection, ObjectPath, OwnedObjectPath};

use crate::sink_write_errors::BusWriteError;

async fn activate(
    connection: &Connection,
    settings_connection: &OwnedObjectPath,
) -> zbus::Result<()> {
    let unset = ObjectPath::from_static_str_unchecked("/");
    network_manager_proxies::network_manager_proxy(connection)
        .await?
        .activate_connection(settings_connection, &unset, &unset)
        .await
        .map(drop)
}

async fn deactivate(
    connection: &Connection,
    active_connection: &OwnedObjectPath,
) -> zbus::Result<()> {
    network_manager_proxies::network_manager_proxy(connection)
        .await?
        .deactivate_connection(active_connection)
        .await
}

async fn toggle_wireless_radio(connection: &Connection) -> zbus::Result<()> {
    let manager = network_manager_proxies::network_manager_proxy(connection).await?;
    let enabled = manager.wireless_enabled().await?;
    manager.set_wireless_enabled(!enabled).await
}

async fn toggle_wwan_radio(connection: &Connection) -> zbus::Result<()> {
    let manager = network_manager_proxies::network_manager_proxy(connection).await?;
    let enabled = manager.wwan_enabled().await?;
    manager.set_wwan_enabled(!enabled).await
}

async fn disconnect_device(device: &DeviceInfo) -> zbus::Result<()> {
    device.proxy.disconnect().await
}

async fn connect_device(connection: &Connection, device: &DeviceInfo) -> zbus::Result<()> {
    let unset = ObjectPath::from_static_str_unchecked("/");
    network_manager_proxies::network_manager_proxy(connection)
        .await?
        .activate_connection(&unset.clone().into(), &device.path, &unset)
        .await
        .map(drop)
}

async fn toggle_device_connection(
    connection: &Connection,
    device: &DeviceInfo,
) -> zbus::Result<()> {
    match device.link_state {
        network_manager_proxies::LinkPhase::Up => disconnect_device(device).await,
        network_manager_proxies::LinkPhase::Switching
        | network_manager_proxies::LinkPhase::Down => connect_device(connection, device).await,
    }
}

pub async fn toggle_wifi_radio(system_bus: SystemBus) -> Result<(), BusWriteError> {
    Ok(toggle_wireless_radio(&system_bus.connection).await?)
}

pub async fn toggle_wifi_adapter(
    system_bus: SystemBus,
    adapter_device: String,
) -> Result<(), BusWriteError> {
    let system = system_bus.connection;
    let Some(wifi_device) = network_manager_proxies::devices(&system)
        .await?
        .into_iter()
        .find(|device| {
            device.kind == network_manager_proxies::DeviceKind::Wifi
                && device.interface == adapter_device.as_str()
        })
    else {
        return Ok(());
    };
    Ok(toggle_device_connection(&system, &wifi_device).await?)
}

pub async fn toggle_ethernet_port(
    system_bus: SystemBus,
    port_name: String,
) -> Result<(), BusWriteError> {
    let system = system_bus.connection;
    let Some(port_device) = network_manager_proxies::devices(&system)
        .await?
        .into_iter()
        .find(|device| {
            device.kind == network_manager_proxies::DeviceKind::Ethernet
                && device.interface == port_name.as_str()
        })
    else {
        return Ok(());
    };
    Ok(toggle_device_connection(&system, &port_device).await?)
}

pub async fn toggle_mobile_radio(system_bus: SystemBus) -> Result<(), BusWriteError> {
    Ok(toggle_wwan_radio(&system_bus.connection).await?)
}

pub async fn toggle_mobile_modem(
    system_bus: SystemBus,
    modem_path: String,
) -> Result<(), BusWriteError> {
    let system = system_bus.connection;
    let Some(modem_device) = network_manager_proxies::modem_device_at(&system, &modem_path).await?
    else {
        tracing::warn!("no NetworkManager device manages the modem at {modem_path}");
        return Ok(());
    };
    Ok(toggle_device_connection(&system, &modem_device).await?)
}

pub async fn switch_nm_connection(
    system_bus: SystemBus,
    connection_switch: NmConnectionSwitch,
) -> Result<(), BusWriteError> {
    let system = system_bus.connection;
    match &connection_switch {
        NmConnectionSwitch::Connect(settings_connection) => {
            activate(&system, settings_connection).await?;
        }
        NmConnectionSwitch::Disconnect(active_connection) => {
            deactivate(&system, active_connection).await?;
        }
    }
    Ok(())
}
