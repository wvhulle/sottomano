use std::{ops::RangeInclusive, time::Duration};

use sottomano_system_readings::{
    container_run_state::RunChange,
    system_protocol_clients::dbus_desktop_buses::{ScopeBus, SystemBus},
    systemd_units_journal::unit_active_state::{UnitChangeFailure, UnitControl},
};

pub const HIBERNATE_DELAY_UNIT_PREFIX: &str = "sottomano-hibernate-delay@";
pub const HIBERNATE_DELAY_DROP_IN: &str = "/etc/systemd/sleep.conf.d/50-sottomano.conf";
pub const HIBERNATE_DELAY_SECONDS: RangeInclusive<u64> = 10..=86_400;

fn hibernate_delay_unit(asleep_for: Duration) -> String {
    let delay_seconds = asleep_for.as_secs().clamp(
        *HIBERNATE_DELAY_SECONDS.start(),
        *HIBERNATE_DELAY_SECONDS.end(),
    );
    format!("{HIBERNATE_DELAY_UNIT_PREFIX}{delay_seconds}.service")
}

pub async fn apply_hibernate_delay(
    system_bus: SystemBus,
    asleep_for: Duration,
) -> Result<(), UnitChangeFailure> {
    UnitControl {
        scope_bus: ScopeBus::SystemWide(system_bus),
        unit: hibernate_delay_unit(asleep_for),
    }
    .apply(RunChange::Start)
    .await
}
