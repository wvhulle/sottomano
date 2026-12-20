use futures::TryFutureExt;

use crate::{PushPolledSource, PushedSource};
#[cfg(test)]
mod upower_battery_reading_tests;

use std::{
    future::ready,
    path::{Path, PathBuf},
    time::Duration,
};

use futures::{
    Stream, StreamExt, TryStreamExt,
    stream::{self, select},
};
use uom::si::{
    electric_charge::microampere_hour,
    electric_current::microampere,
    electric_potential::microvolt,
    energy::microwatt_hour,
    f64::{ElectricCharge, ElectricCurrent, ElectricPotential, Energy, Power, Ratio},
    power::{microwatt, watt},
    ratio::{percent, ratio},
};
use zbus::{Connection, OwnedObjectPath, proxy, proxy::CacheProperties};

use crate::{
    Source,
    backing_service_availability::Availability,
    blocking_background_work::blocking_poll,
    host_machine_identity::udev_hardware_identity::{
        DeviceIdentity, HardwareText, sysfs_attribute,
    },
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure},
    system_protocol_clients::{
        dbus_change_signals::{change_triggers, properties_changed_rule},
        dbus_desktop_buses::SystemBus,
        sysfs_attribute_reads::{FileReadError, parse_field, read_field, read_i64, read_trimmed},
        udev_device_events::{device_events, subsystem_device_paths},
    },
};

const BATTERY_POLLING: Duration = BATTERY_POLL_INTERVAL;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargeBehaviour {
    Auto,
    InhibitCharge,
    ForceDischarge,
}

impl ChargeBehaviour {
    fn selected_in(choices: &str) -> Option<Self> {
        let selected = choices
            .split_whitespace()
            .find_map(|choice| choice.strip_prefix('[')?.strip_suffix(']'))?;
        match selected {
            "auto" => Some(Self::Auto),
            "inhibit-charge" => Some(Self::InhibitCharge),
            "force-discharge" => Some(Self::ForceDischarge),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleReason {
    Full,
    AtLimit,
    Inhibited,
    Unexplained,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChargeStatus {
    Charging,
    Discharging,
    Full,
    NotCharging,
    #[default]
    Unreported,
}

impl From<&str> for ChargeStatus {
    fn from(status: &str) -> Self {
        match status {
            "Charging" => Self::Charging,
            "Discharging" => Self::Discharging,
            "Full" => Self::Full,
            "Not charging" => Self::NotCharging,
            _ => Self::Unreported,
        }
    }
}

impl ChargeStatus {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Charging => "Charging",
            Self::Discharging => "Discharging",
            Self::Full => "Full",
            Self::NotCharging => "Not charging",
            Self::Unreported => "Unknown",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    pub status: ChargeStatus,
    pub capacity: Ratio,
    pub energy: Energy,
    pub energy_full: Energy,
    pub power: Power,
    pub charge_limit: Ratio,
    pub charge_behaviour: ChargeBehaviour,
    pub serial: String,
    pub identity: DeviceIdentity,
    pub technology: HardwareText,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChargerSupply {
    Online(ChargerLimit),
    NoChargerOnline,
}

impl Source for ChargerSupply {
    type SourceError = FileReadError;
    type SourceInputs = ();

    const NAME: &'static str = "Charger";
}

impl PushedSource for ChargerSupply {
    fn pushed_values(
        (): Self::SourceInputs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        device_events(POWER_SUPPLY_SUBSYSTEM).triggered_rereads(|| {
            blocking_poll(|| {
                Ok(subsystem_device_paths(POWER_SUPPLY_SUBSYSTEM)
                    .map_err(|enumeration_failure| FileReadError::Udev(enumeration_failure.kind()))?
                    .iter()
                    .find_map(|supply| ChargerLimit::read_online_supply(supply))
                    .map_or(ChargerSupply::NoChargerOnline, ChargerSupply::Online))
            })
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChargerLimit {
    pub voltage: ElectricPotential,
    pub current: ElectricCurrent,
}

impl ChargerLimit {
    #[must_use]
    pub fn power(self) -> Power {
        self.voltage * self.current
    }

    fn read_online_supply(dir: &Path) -> Option<Self> {
        let online = read_trimmed(dir.join("online")).is_some_and(|online| online == "1");
        let limit = ChargerLimit {
            voltage: ElectricPotential::new::<microvolt>(read_i64(dir.join("voltage_max"))? as f64),
            current: ElectricCurrent::new::<microampere>(read_i64(dir.join("current_max"))? as f64),
        };
        (online && limit.power() > Power::new::<watt>(0.0)).then_some(limit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChargingSample {
    pub state_of_charge: Ratio,
    pub power: Power,
}

impl Battery {
    #[must_use]
    pub fn idle_reason(&self) -> Option<IdleReason> {
        match self.status {
            ChargeStatus::Full => Some(IdleReason::Full),
            ChargeStatus::NotCharging => Some(self.not_charging_reason()),
            ChargeStatus::Charging | ChargeStatus::Discharging | ChargeStatus::Unreported => None,
        }
    }

    fn not_charging_reason(&self) -> IdleReason {
        if self.charge_behaviour == ChargeBehaviour::InhibitCharge {
            IdleReason::Inhibited
        } else if self.capacity >= self.charge_limit {
            IdleReason::AtLimit
        } else {
            IdleReason::Unexplained
        }
    }

    #[must_use]
    pub fn charging_sample(&self, min_power: Power) -> Option<ChargingSample> {
        let usable = self.status == ChargeStatus::Charging
            && self.power > min_power
            && self.energy_full > Energy::default();
        usable.then(|| ChargingSample {
            state_of_charge: self.energy / self.energy_full,
            power: self.power,
        })
    }
}

impl Source for Battery {
    type SourceError = FileReadError;
    type SourceInputs = SystemBus;

    const NAME: &'static str = "Battery";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus: SystemBus = inputs.clone();
        let system = system_bus.connection;
        present(system.clone()).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(FileReadError::Missing("battery")),
        })
    }
}

impl PushPolledSource for Battery {
    type PollState = ();

    fn change_triggers(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus: SystemBus = inputs.clone();
        let system = system_bus.connection;
        supply_state_changes(system.clone())
            .map_err(ChangeWatchFailure::from)
            .map(|trigger| trigger.map_err(Self::SourceError::from))
    }

    async fn poll(
        _inputs: &Self::SourceInputs,
        _poll_state: &mut (),
    ) -> Result<Self, Self::SourceError> {
        blocking_poll(read_battery).await
    }

    fn poll_period(&self) -> Duration {
        BATTERY_POLLING
    }
}

pub const BATTERY_POLL_INTERVAL: Duration = Duration::from_secs(5);
const UPOWER_SERVICE: &str = "org.freedesktop.UPower";
const UPOWER_DEVICE_INTERFACE: &str = "org.freedesktop.UPower.Device";

#[proxy(
    interface = "org.freedesktop.UPower",
    default_service = "org.freedesktop.UPower",
    default_path = "/org/freedesktop/UPower"
)]
trait UPower {
    #[zbus(signal)]
    fn device_added(&self, device: OwnedObjectPath) -> zbus::Result<()>;
    #[zbus(signal)]
    fn device_removed(&self, device: OwnedObjectPath) -> zbus::Result<()>;
}

fn present(system: Connection) -> impl Stream<Item = Availability> + Send {
    device_changes(system).try_flatten_stream().map(|present| {
        present.unwrap_or_else(|error| {
            tracing::warn!(%error, "upower device watch");
            battery_availability()
        })
    })
}

fn battery_availability() -> Availability {
    match first_power_supply("BAT") {
        Some(_) => Availability::Available,
        None => Availability::Unavailable,
    }
}

async fn device_changes(
    system: Connection,
) -> zbus::Result<impl Stream<Item = zbus::Result<Availability>> + Send> {
    let upower = UPowerProxy::builder(&system)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let changes = select(
        upower.receive_device_added().await?.map(drop),
        upower.receive_device_removed().await?.map(drop),
    );
    Ok(stream::once(ready(()))
        .chain(changes)
        .map(|()| Ok(battery_availability())))
}

fn supply_state_changes(system: Connection) -> impl Stream<Item = zbus::Result<()>> + Send {
    async move {
        let rules = [properties_changed_rule(
            UPOWER_SERVICE,
            UPOWER_DEVICE_INTERFACE,
        )?];
        change_triggers(&system, rules).await
    }
    .try_flatten_stream()
}

fn read_battery() -> Result<Battery, FileReadError> {
    let dir = first_power_supply("BAT").ok_or(FileReadError::NoBattery)?;
    Ok(Battery {
        status: ChargeStatus::from(read_field(&dir.join("status"))?.as_str()),
        capacity: Ratio::new::<percent>(parse_field(&dir.join("capacity"))?),
        energy: energy(&dir, "energy_now", "charge_now")?,
        energy_full: energy(&dir, "energy_full", "charge_full")?,
        power: power(&dir)?,
        charge_limit: read_i64(dir.join("charge_control_end_threshold"))
            .map_or(Ratio::new::<ratio>(1.0), |limit| {
                Ratio::new::<percent>(limit as f64)
            }),
        charge_behaviour: read_trimmed(dir.join("charge_behaviour"))
            .and_then(|choices| ChargeBehaviour::selected_in(&choices))
            .unwrap_or(ChargeBehaviour::Auto),
        serial: read_trimmed(dir.join("serial_number")).unwrap_or_default(),
        identity: DeviceIdentity::read_power_supply(&dir),
        technology: sysfs_attribute(dir.join("technology")),
    })
}

fn voltage(dir: &Path) -> Option<ElectricPotential> {
    Some(ElectricPotential::new::<microvolt>(
        read_i64(dir.join("voltage_now"))? as f64,
    ))
}

fn unreadable(dir: &Path, file: &str) -> FileReadError {
    FileReadError::Unreadable(dir.join(file).display().to_string())
}

fn energy(dir: &Path, energy_file: &str, charge_file: &str) -> Result<Energy, FileReadError> {
    read_i64(dir.join(energy_file))
        .map(|uwh| Energy::new::<microwatt_hour>(uwh as f64))
        .or_else(|| {
            let charge =
                ElectricCharge::new::<microampere_hour>(read_i64(dir.join(charge_file))? as f64);
            Some(charge * voltage(dir)?)
        })
        .ok_or_else(|| unreadable(dir, energy_file))
}

fn power(dir: &Path) -> Result<Power, FileReadError> {
    read_i64(dir.join("power_now"))
        .map(|uw| Power::new::<microwatt>(uw as f64))
        .or_else(|| {
            let current =
                ElectricCurrent::new::<microampere>(read_i64(dir.join("current_now"))? as f64);
            Some(current * voltage(dir)?)
        })
        .map(Power::abs)
        .ok_or_else(|| unreadable(dir, "power_now"))
}

const POWER_SUPPLY_SUBSYSTEM: &str = "power_supply";

fn first_power_supply(prefix: &str) -> Option<PathBuf> {
    subsystem_device_paths(POWER_SUPPLY_SUBSYSTEM)
        .inspect_err(|enumeration_failure| {
            tracing::warn!(error = %enumeration_failure, "power supplies: udev enumeration failed");
        })
        .ok()?
        .into_iter()
        .find(|supply_path| {
            supply_path
                .file_name()
                .and_then(|file_name| file_name.to_str())
                .is_some_and(|file_name| file_name.starts_with(prefix))
        })
}
