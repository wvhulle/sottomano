use sottomano_system_readings::{
    battery_power_profiles::power_profiles_daemon::{self, Profile},
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use crate::sink_write_errors::BusWriteError;

pub async fn set(system_bus: SystemBus, profile: Profile) -> Result<(), BusWriteError> {
    let power_profiles = power_profiles_daemon::system_power_profiles(&system_bus)
        .await
        .map_err(|_| BusWriteError::ServiceUnreachable("power-profiles-daemon"))?;
    Ok(power_profiles.set_active_profile(profile.name()).await?)
}
