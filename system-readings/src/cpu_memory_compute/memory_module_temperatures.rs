use std::time::Duration;

use futures::Stream;
use uom::si::f64::ThermodynamicTemperature;

use super::hwmon_temperature_sensors::{HwmonChip, TemperatureSensor};
use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::{PreparedOnce, blocking_poll_carrying},
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const MEMORY_MODULE_TEMPERATURES_POLLING: Duration = Duration::from_secs(3);

const MEMORY_MODULE_SENSOR_CHIPS: [&str; 2] = ["spd5118", "jc42"];

#[derive(Debug, Clone, PartialEq)]
pub struct MemoryModuleTemperatures {
    pub modules: Vec<MemoryModuleTemperature>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MemoryModuleTemperature {
    pub bus_address: String,
    pub temperature: ThermodynamicTemperature,
}

#[derive(Debug, Clone, Hash)]
pub struct MemoryModuleTemperaturesSource;

impl Source for MemoryModuleTemperaturesSource {
    type Value = MemoryModuleTemperatures;
    type SourceError = FileReadError;

    const NAME: &'static str = "Module temperatures";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for MemoryModuleTemperaturesSource {
    const POLL_PERIOD: Duration = MEMORY_MODULE_TEMPERATURES_POLLING;

    type PollState = PreparedOnce<Vec<MemoryModuleSensor>>;

    async fn poll(
        &self,
        sensors: &mut PreparedOnce<Vec<MemoryModuleSensor>>,
    ) -> Result<MemoryModuleTemperatures, Self::SourceError> {
        blocking_poll_carrying(sensors, |sensors| {
            Ok(MemoryModuleTemperatures {
                modules: sensors
                    .prepared_with(MemoryModuleSensor::discover)
                    .iter()
                    .filter_map(MemoryModuleSensor::read)
                    .collect(),
            })
        })
        .await
    }
}

#[derive(Debug, Clone)]
pub struct MemoryModuleSensor {
    bus_address: String,
    chip: HwmonChip,
    sensor: TemperatureSensor,
}

impl MemoryModuleSensor {
    fn discover() -> Vec<Self> {
        let mut sensors: Vec<Self> = HwmonChip::all()
            .into_iter()
            .filter(|chip| MEMORY_MODULE_SENSOR_CHIPS.contains(&chip.name.as_str()))
            .filter_map(|chip| {
                Some(MemoryModuleSensor {
                    bus_address: chip.device_name()?,
                    sensor: chip.temperature_sensors().into_iter().next()?,
                    chip,
                })
            })
            .collect();
        sensors.sort_by(|first, second| first.bus_address.cmp(&second.bus_address));
        sensors
    }

    fn read(&self) -> Option<MemoryModuleTemperature> {
        Some(MemoryModuleTemperature {
            bus_address: self.bus_address.clone(),
            temperature: self.chip.temperature(&self.sensor)?,
        })
    }
}
