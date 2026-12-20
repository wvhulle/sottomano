use std::{ops::RangeInclusive, path::PathBuf};

use sottomano_toml_config::panel_menus::hardware_menu::temperature_sensors::{
    SensorChoice, SensorLabel,
};
use udev::{Device, Enumerator};
use uom::si::{f64::ThermodynamicTemperature, thermodynamic_temperature::degree_celsius};

use crate::system_protocol_clients::{
    udev_device_attributes::DeviceAttributes, udev_device_events::subsystem_devices,
};

const HWMON_SUBSYSTEM: &str = "hwmon";
const PLAUSIBLE_LIMIT_CELSIUS: RangeInclusive<f64> = 1.0..=150.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HwmonChip {
    pub name: String,
    syspath: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemperatureSensor {
    pub index: u32,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitKind {
    Max,
    Crit,
}

impl HwmonChip {
    #[must_use]
    pub fn all() -> Vec<Self> {
        subsystem_devices(HWMON_SUBSYSTEM)
            .inspect_err(|enumeration_failure| {
                tracing::warn!(error = %enumeration_failure, "hwmon: cannot enumerate chips");
            })
            .ok()
            .unwrap_or_default()
            .iter()
            .filter_map(Self::named)
            .collect()
    }

    #[must_use]
    pub fn device_chips(device: &Device) -> Vec<Self> {
        let descendant_chips = Enumerator::new().and_then(|mut enumerator| {
            enumerator.match_subsystem(HWMON_SUBSYSTEM)?;
            enumerator.match_parent(device)?;
            Ok(enumerator.scan_devices()?.collect::<Vec<Device>>())
        });
        let mut chips: Vec<Self> = descendant_chips
            .inspect_err(|enumeration_failure| {
                tracing::debug!(device = %device.syspath().display(), error = %enumeration_failure, "hwmon: cannot enumerate device chips");
            })
            .ok()
            .unwrap_or_default()
            .iter()
            .filter_map(Self::named)
            .collect();
        chips.sort_by(|first, second| first.syspath.cmp(&second.syspath));
        chips
    }

    #[must_use]
    pub fn chosen(choice: &SensorChoice) -> Vec<ChosenSensors> {
        match choice {
            SensorChoice::Automatic => Vec::new(),
            SensorChoice::Chip { chip, label } => Self::all()
                .into_iter()
                .filter(|candidate| &candidate.name == chip)
                .map(|candidate| {
                    let sensors = candidate.labelled(label);
                    ChosenSensors {
                        chip: candidate,
                        sensors,
                    }
                })
                .filter(|chosen| !chosen.sensors.is_empty())
                .collect(),
        }
    }

    fn named(device: &Device) -> Option<Self> {
        Some(HwmonChip {
            name: device.attribute_text("name")?,
            syspath: device.syspath().to_path_buf(),
        })
    }

    fn device(&self) -> Option<Device> {
        Device::from_syspath(&self.syspath)
            .inspect_err(|lookup_failure| {
                tracing::debug!(chip = %self.syspath.display(), error = %lookup_failure, "hwmon: chip is gone");
            })
            .ok()
    }

    #[must_use]
    pub fn device_name(&self) -> Option<String> {
        Some(self.device()?.parent()?.sysname().to_str()?.to_owned())
    }

    #[must_use]
    pub fn temperature_sensors(&self) -> Vec<TemperatureSensor> {
        let Some(device) = self.device() else {
            return Vec::new();
        };
        let mut sensors: Vec<TemperatureSensor> = device
            .attributes()
            .filter_map(|attribute| {
                let index_digits = attribute
                    .name()
                    .to_str()?
                    .strip_prefix("temp")?
                    .strip_suffix("_input")?;
                let index = index_digits
                    .parse()
                    .inspect_err(|parse_failure| {
                        tracing::warn!(chip = %self.syspath.display(), error = %parse_failure, "hwmon: invalid temperature sensor index");
                    })
                    .ok()?;
                Some(TemperatureSensor {
                    index,
                    label: device.attribute_text(&format!("temp{index}_label"))
                        .unwrap_or_else(|| format!("temp{index}")),
                })
            })
            .collect();
        sensors.sort_by_key(|sensor| sensor.index);
        sensors
    }

    #[must_use]
    pub fn labelled(&self, label: &SensorLabel) -> Vec<TemperatureSensor> {
        self.temperature_sensors()
            .into_iter()
            .filter(|sensor| match label {
                SensorLabel::Any => true,
                SensorLabel::Named(name) => &sensor.label == name,
            })
            .collect()
    }

    pub fn temperature(&self, sensor: &TemperatureSensor) -> Option<ThermodynamicTemperature> {
        self.millidegrees(sensor, "input")
            .map(celsius_from_millidegrees)
    }

    pub fn limit(
        &self,
        sensor: &TemperatureSensor,
        kind: LimitKind,
    ) -> Option<ThermodynamicTemperature> {
        let suffix = match kind {
            LimitKind::Max => "max",
            LimitKind::Crit => "crit",
        };
        self.millidegrees(sensor, suffix)
            .map(celsius_from_millidegrees)
            .filter(|limit| PLAUSIBLE_LIMIT_CELSIUS.contains(&limit.get::<degree_celsius>()))
    }

    fn millidegrees(&self, sensor: &TemperatureSensor, suffix: &str) -> Option<i64> {
        self.device()?
            .parsed_attribute(&format!("temp{}_{suffix}", sensor.index))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChosenSensors {
    pub chip: HwmonChip,
    pub sensors: Vec<TemperatureSensor>,
}

#[must_use]
pub fn celsius_from_millidegrees(millidegrees: i64) -> ThermodynamicTemperature {
    ThermodynamicTemperature::new::<degree_celsius>(millidegrees as f64 / 1000.0)
}
