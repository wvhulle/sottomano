use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::ScopeBus,
    systemd_units_journal::failed_units::FailedUnitRestart,
};
use zbus::proxy::CacheProperties;
use zbus_systemd::systemd1::ManagerProxy;

use crate::sink_write_errors::BusWriteError;

pub async fn restart_failed_unit(
    scope_bus: ScopeBus,
    failed_unit_restart: FailedUnitRestart,
) -> Result<(), BusWriteError> {
    ManagerProxy::builder(scope_bus.connection())
        .cache_properties(CacheProperties::No)
        .build()
        .await?
        .restart_unit(failed_unit_restart.unit.clone(), "replace".to_owned())
        .await?;
    Ok(())
}
