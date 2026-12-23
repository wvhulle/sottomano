use futures::{TryFutureExt, stream::FusedStream};

use crate::{PushPolledSource, system_protocol_clients::udev_device_attributes::DeviceAttributes};
#[cfg(test)]
mod upower_battery_reading_tests;

use std::{future::ready, time::Duration};

use futures::{
    Stream, StreamExt, TryStreamExt,
    stream::{self, select},
};
use udev::Device;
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
    ReadCadence, Source,
    backing_service_availability::Availability,
    blocking_background_work::blocking_poll,
    host_machine_identity::udev_hardware_identity::{DeviceIdentity, HardwareText},
    source_loops::{ChangeTriggerStreams, ChangeWatchFailure, push_poll_cadence, push_poll_loop},
    system_protocol_clients::{
        dbus_change_signals::{change_triggers, properties_changed_rule},
        dbus_desktop_buses::SystemBus,
        sysfs_attribute_reads::{BatteryAttribute, FileReadError, KernelReportError},
        udev_device_events::{device_events, subsystem_devices},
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

#[derive(Debug, Clone, Hash)]
pub struct ChargerSupplySource;

impl Source for ChargerSupplySource {
    type Value = ChargerSupply;
    type SourceError = FileReadError;

    const NAME: &'static str = "Charger";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ChargerSupply, Self::SourceError>> + Send + 'static {
        device_events(POWER_SUPPLY_SUBSYSTEM)
            .triggered_rereads(|| {
                blocking_poll(|| {
                    Ok(subsystem_devices(POWER_SUPPLY_SUBSYSTEM)
                        .map_err(|enumeration_failure| {
                            FileReadError::Udev(enumeration_failure.kind())
                        })?
                        .iter()
                        .find_map(ChargerLimit::read_online_supply)
                        .map_or(ChargerSupply::NoChargerOnline, ChargerSupply::Online))
                })
            })
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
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

    fn read_online_supply(supply: &Device) -> Option<Self> {
        let online = supply
            .attribute_text("online")
            .is_some_and(|online| online == "1");
        let limit = ChargerLimit {
            voltage: ElectricPotential::new::<microvolt>(supply.parsed_attribute("voltage_max")?),
            current: ElectricCurrent::new::<microampere>(supply.parsed_attribute("current_max")?),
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

#[derive(Debug, Clone, Hash)]
pub struct BatterySource {
    pub system_bus: SystemBus,
}

impl Source for BatterySource {
    type Value = Battery;
    type SourceError = FileReadError;

    const NAME: &'static str = "Battery";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        let system = system_bus.connection;
        present(system.clone()).map(|availability| match availability {
            Availability::Available => Ok(()),
            Availability::Unavailable => Err(FileReadError::Missing("battery")),
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        push_poll_loop(self)
    }

    fn read_cadence(value: &Self::Value) -> ReadCadence {
        push_poll_cadence::<Self>(value)
    }
}

impl PushPolledSource for BatterySource {
    type PollState = ();

    fn change_triggers(
        &self,
    ) -> impl FusedStream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let system_bus = self.system_bus.clone();
        let system = system_bus.connection;
        supply_state_changes(system.clone())
            .map_err(ChangeWatchFailure::from)
            .map(|trigger| trigger.map_err(Self::SourceError::from))
            .fuse()
    }

    async fn poll(&self, _poll_state: &mut ()) -> Result<Battery, Self::SourceError> {
        blocking_poll(read_battery).await
    }

    fn poll_period(_value: &Self::Value) -> Duration {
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
    let battery = first_power_supply("BAT").ok_or(FileReadError::NoBattery)?;
    let missing = KernelReportError::BatteryAttributeMissing;
    Ok(Battery {
        status: ChargeStatus::from(
            battery
                .attribute_text("status")
                .ok_or(missing(BatteryAttribute::Status))?
                .as_str(),
        ),
        capacity: Ratio::new::<percent>(
            battery
                .parsed_attribute("capacity")
                .ok_or(missing(BatteryAttribute::Capacity))?,
        ),
        energy: energy(&battery, "energy_now", "charge_now")
            .ok_or(missing(BatteryAttribute::Energy))?,
        energy_full: energy(&battery, "energy_full", "charge_full")
            .ok_or(missing(BatteryAttribute::EnergyFull))?,
        power: power(&battery).ok_or(missing(BatteryAttribute::Power))?,
        charge_limit: battery
            .parsed_attribute::<f64>("charge_control_end_threshold")
            .map_or(Ratio::new::<ratio>(1.0), Ratio::new::<percent>),
        charge_behaviour: battery
            .attribute_text("charge_behaviour")
            .and_then(|choices| ChargeBehaviour::selected_in(&choices))
            .unwrap_or(ChargeBehaviour::Auto),
        serial: battery.attribute_text("serial_number").unwrap_or_default(),
        identity: DeviceIdentity::read_power_supply(&battery),
        technology: battery.hardware_text("technology"),
    })
}

fn voltage(supply: &Device) -> Option<ElectricPotential> {
    supply
        .parsed_attribute("voltage_now")
        .map(ElectricPotential::new::<microvolt>)
}

fn energy(supply: &Device, energy_attribute: &str, charge_attribute: &str) -> Option<Energy> {
    supply
        .parsed_attribute(energy_attribute)
        .map(Energy::new::<microwatt_hour>)
        .or_else(|| {
            let charge =
                ElectricCharge::new::<microampere_hour>(supply.parsed_attribute(charge_attribute)?);
            Some(charge * voltage(supply)?)
        })
}

fn power(supply: &Device) -> Option<Power> {
    supply
        .parsed_attribute("power_now")
        .map(Power::new::<microwatt>)
        .or_else(|| {
            let current =
                ElectricCurrent::new::<microampere>(supply.parsed_attribute("current_now")?);
            Some(current * voltage(supply)?)
        })
        .map(Power::abs)
}

const POWER_SUPPLY_SUBSYSTEM: &str = "power_supply";

fn first_power_supply(prefix: &str) -> Option<Device> {
    subsystem_devices(POWER_SUPPLY_SUBSYSTEM)
        .inspect_err(|enumeration_failure| {
            tracing::warn!(error = %enumeration_failure, "power supplies: udev enumeration failed");
        })
        .ok()?
        .into_iter()
        .find(|supply| {
            supply
                .sysname()
                .to_str()
                .is_some_and(|supply_name| supply_name.starts_with(prefix))
        })
}
