use std::{
    cmp::Ordering,
    collections::HashMap,
    time::{Duration, SystemTime},
};

use futures::{Stream, stream};
use sottomano_toml_config::{
    panel_menus::hardware_menu::temperature_sensors::{
        SensorChoice, SensorConfig, ThresholdOverrides,
    },
    severity::Severity,
};
use tokio::task::spawn_blocking;
use uom::si::{
    f64::{TemperatureInterval, ThermodynamicTemperature},
    temperature_interval,
    thermodynamic_temperature::kelvin,
};

use super::{
    CoreDevice, core_devices,
    cpu_topology::CpuTopology,
    hwmon_temperature_sensors::{ChosenSensors, HwmonChip, LimitKind, TemperatureSensor},
};
use crate::{
    PolledSource, Source, SourcePresence,
    blocking_background_work::{Panicked, PreparedOnce, blocking_poll_carrying},
    cpu_memory_compute::temperature_thresholds::{TemperatureThresholds, ThresholdBasis, celsius},
    system_protocol_clients::{
        sysfs_attribute_reads::FileReadError, udev_device_attributes::DeviceAttributes,
    },
};

const WARNING_MARGIN_CELSIUS: f64 = 20.0;
const CRITICAL_MARGIN_CELSIUS: f64 = 5.0;
const UNREPORTED_WARNING_CELSIUS: f64 = 70.0;
const UNREPORTED_CRITICAL_CELSIUS: f64 = 85.0;

mod cpu_package_sensors;

use cpu_package_sensors::detected_cpu_sensors;

use crate::{ReadCadence, source_loops::poll_loop};

const TEMPERATURE_POLLING: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq)]
pub struct TemperatureSample {
    pub chip: String,
    pub label: String,
    pub temperature: ThermodynamicTemperature,
    pub limit: ThrottleLimit,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThrottleLimit {
    Unreported,
    ThrottlesAt(ThermodynamicTemperature),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriticalOnset {
    BelowCritical,
    CriticalSince(SystemTime),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoreTemperature {
    pub core: u32,
    pub temperature: ThermodynamicTemperature,
    pub limit: ThrottleLimit,
    pub overrides: ThresholdOverrides,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Temperature {
    pub samples: Vec<TemperatureSample>,
    pub throttle_limit: ThrottleLimit,
    pub overrides: ThresholdOverrides,
    pub critical_since: CriticalOnset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CpuCoreTemperatures {
    pub cores: Vec<CoreTemperature>,
    pub topology: CpuTopology,
}

#[derive(Debug, Clone, Hash)]
pub struct CpuCoreTemperaturesSource {
    pub overrides: ThresholdOverrides,
}

impl Source for CpuCoreTemperaturesSource {
    type Value = CpuCoreTemperatures;
    type SourceError = FileReadError;

    const NAME: &'static str = "Chiplets";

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

impl PolledSource for CpuCoreTemperaturesSource {
    const POLL_PERIOD: Duration = TEMPERATURE_POLLING;

    type PollState = PreparedOnce<CpuTopology>;

    async fn poll(
        &self,
        topology: &mut PreparedOnce<CpuTopology>,
    ) -> Result<CpuCoreTemperatures, Self::SourceError> {
        let overrides = &self.overrides;
        let overrides = *overrides;
        blocking_poll_carrying(topology, move |topology| {
            Ok(CpuCoreTemperatures {
                cores: core_temperatures(overrides),
                topology: topology.prepared_with(CpuTopology::detect).clone(),
            })
        })
        .await
    }
}

fn margin(degrees: f64) -> TemperatureInterval {
    TemperatureInterval::new::<temperature_interval::degree_celsius>(degrees)
}

#[must_use]
pub fn cpu_thresholds(
    limit: ThrottleLimit,
    overrides: ThresholdOverrides,
) -> TemperatureThresholds {
    let from_hardware = match limit {
        ThrottleLimit::ThrottlesAt(throttle) => TemperatureThresholds {
            warning: throttle - margin(WARNING_MARGIN_CELSIUS),
            critical: throttle - margin(CRITICAL_MARGIN_CELSIUS),
            basis: ThresholdBasis::BelowThrottle(throttle),
        },
        ThrottleLimit::Unreported => TemperatureThresholds {
            warning: celsius(UNREPORTED_WARNING_CELSIUS),
            critical: celsius(UNREPORTED_CRITICAL_CELSIUS),
            basis: ThresholdBasis::Assumed,
        },
    };
    from_hardware.overridden_by(overrides)
}

impl Temperature {
    #[must_use]
    pub fn thresholds(&self) -> TemperatureThresholds {
        cpu_thresholds(self.throttle_limit, self.overrides)
    }

    fn temperatures(&self) -> impl Iterator<Item = ThermodynamicTemperature> + '_ {
        self.samples.iter().map(|sample| sample.temperature)
    }

    pub fn hottest(&self) -> ThermodynamicTemperature {
        self.temperatures()
            .fold(self.average(), ThermodynamicTemperature::max)
    }

    #[must_use]
    pub fn average(&self) -> ThermodynamicTemperature {
        let total_kelvin: f64 = self
            .temperatures()
            .map(|temperature| temperature.get::<kelvin>())
            .sum();
        ThermodynamicTemperature::new::<kelvin>(total_kelvin / self.samples.len() as f64)
    }

    pub fn lowest(&self) -> Option<ThermodynamicTemperature> {
        self.temperatures().reduce(ThermodynamicTemperature::min)
    }

    #[must_use]
    pub fn hottest_sample(&self) -> Option<&TemperatureSample> {
        self.samples.iter().max_by(|earlier_sample, later_sample| {
            earlier_sample
                .temperature
                .partial_cmp(&later_sample.temperature)
                .unwrap_or(Ordering::Equal)
        })
    }
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum CpuTemperatureError {
    #[error("no matching temperature sensor in /sys/class/hwmon")]
    NoTemperatureSensor,
    #[error("sensor read panicked")]
    Panicked,
}

impl From<Panicked> for CpuTemperatureError {
    fn from(Panicked: Panicked) -> Self {
        CpuTemperatureError::Panicked
    }
}

pub struct TemperatureWatch {
    probe: PreparedOnce<TemperatureProbe>,
    earliest_critical: CriticalOnset,
}

impl Default for TemperatureWatch {
    fn default() -> Self {
        Self {
            probe: PreparedOnce::Unprepared,
            earliest_critical: CriticalOnset::BelowCritical,
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CpuTemperatureSource {
    pub config: SensorConfig,
}

impl Source for CpuTemperatureSource {
    type Value = Temperature;
    type SourceError = CpuTemperatureError;

    const NAME: &'static str = "CPU temperature";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let config = &self.config;
        let choice = config.sensor.clone();
        stream::once(async move {
            match spawn_blocking(move || cpu_sensors(&choice)).await {
                Ok(sensors) if !sensors.is_empty() => Ok(()),
                Ok(_) | Err(_) => Err(CpuTemperatureError::NoTemperatureSensor),
            }
        })
    }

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

impl PolledSource for CpuTemperatureSource {
    const POLL_PERIOD: Duration = TEMPERATURE_POLLING;

    type PollState = TemperatureWatch;

    async fn poll(&self, watch: &mut TemperatureWatch) -> Result<Temperature, Self::SourceError> {
        let config = self.config.clone();
        blocking_poll_carrying(watch, move |watch| {
            let probe = watch.probe.prepared_with(|| TemperatureProbe {
                sensors: cpu_sensors(&config.sensor),
                config,
            });
            match read_temperature(probe) {
                Ok(sample) => {
                    watch.earliest_critical = match sample.critical_since {
                        CriticalOnset::BelowCritical => CriticalOnset::BelowCritical,
                        CriticalOnset::CriticalSince(now) => match watch.earliest_critical {
                            earliest @ CriticalOnset::CriticalSince(_) => earliest,
                            CriticalOnset::BelowCritical => CriticalOnset::CriticalSince(now),
                        },
                    };
                    Ok(Temperature {
                        critical_since: watch.earliest_critical,
                        ..sample
                    })
                }
                Err(read_failure) => {
                    watch.earliest_critical = CriticalOnset::BelowCritical;
                    Err(read_failure)
                }
            }
        })
        .await
    }
}

#[derive(Debug, Clone)]
pub struct TemperatureProbe {
    sensors: Vec<ChosenSensors>,
    config: SensorConfig,
}

fn read_temperature(probe: &TemperatureProbe) -> Result<Temperature, CpuTemperatureError> {
    let samples: Vec<TemperatureSample> = probe
        .sensors
        .iter()
        .flat_map(ChosenSensors::samples)
        .collect();
    if samples.is_empty() {
        return Err(CpuTemperatureError::NoTemperatureSensor);
    }
    let temperature = Temperature {
        throttle_limit: throttle_limit(&samples),
        samples,
        overrides: probe.config.overrides(),
        critical_since: CriticalOnset::BelowCritical,
    };
    let critical_since =
        if temperature.thresholds().level(temperature.hottest()) == Severity::Critical {
            CriticalOnset::CriticalSince(SystemTime::now())
        } else {
            CriticalOnset::BelowCritical
        };
    Ok(Temperature {
        critical_since,
        ..temperature
    })
}

fn cpu_sensors(choice: &SensorChoice) -> Vec<ChosenSensors> {
    match choice {
        SensorChoice::Automatic => detected_cpu_sensors(),
        SensorChoice::Chip { .. } => HwmonChip::chosen(choice),
    }
}

impl ChosenSensors {
    fn samples(&self) -> Vec<TemperatureSample> {
        self.sensors
            .iter()
            .filter_map(|sensor| {
                Some(TemperatureSample {
                    chip: self.chip.name.clone(),
                    label: sensor.label.clone(),
                    temperature: self.chip.temperature(sensor)?,
                    limit: critical_throttle_limit(&self.chip, sensor),
                })
            })
            .collect()
    }
}

fn critical_throttle_limit(chip: &HwmonChip, sensor: &TemperatureSensor) -> ThrottleLimit {
    chip.limit(sensor, LimitKind::Crit)
        .map_or(ThrottleLimit::Unreported, ThrottleLimit::ThrottlesAt)
}

fn throttle_limit(samples: &[TemperatureSample]) -> ThrottleLimit {
    samples
        .iter()
        .filter_map(|sample| match sample.limit {
            ThrottleLimit::ThrottlesAt(limit) => Some(limit),
            ThrottleLimit::Unreported => None,
        })
        .reduce(ThermodynamicTemperature::min)
        .map_or(ThrottleLimit::Unreported, ThrottleLimit::ThrottlesAt)
}

fn core_temperatures(overrides: ThresholdOverrides) -> Vec<CoreTemperature> {
    let by_physical_core = physical_core_temperatures();
    let mut cores: Vec<CoreTemperature> = core_devices()
        .iter()
        .filter_map(|CoreDevice { core, device }| {
            let physical_core: u32 = device.parsed_attribute("topology/core_id")?;
            let sample = by_physical_core.get(&physical_core)?;
            Some(CoreTemperature {
                core: *core,
                temperature: sample.temperature,
                limit: sample.limit,
                overrides,
            })
        })
        .collect();
    cores.sort_by_key(|core| core.core);
    cores
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SensorSample {
    temperature: ThermodynamicTemperature,
    limit: ThrottleLimit,
}

fn physical_core_temperatures() -> HashMap<u32, SensorSample> {
    HwmonChip::all()
        .into_iter()
        .filter(|chip| chip.name.starts_with("coretemp"))
        .flat_map(|chip| {
            chip.temperature_sensors()
                .into_iter()
                .filter_map(move |sensor| {
                    let physical_core = sensor
                        .label
                        .strip_prefix("Core ")?
                        .parse()
                        .inspect_err(|parse_failure| {
                            tracing::warn!(label = ?sensor.label, error = %parse_failure, "cpu temperature: invalid core number in sensor label");
                        })
                        .ok()?;
                    let sample = SensorSample {
                        temperature: chip.temperature(&sensor)?,
                        limit: critical_throttle_limit(&chip, &sensor),
                    };
                    Some((physical_core, sample))
                })
        })
        .collect()
}

impl From<CpuTemperatureError> for SourcePresence {
    fn from(failure: CpuTemperatureError) -> Self {
        match failure {
            CpuTemperatureError::NoTemperatureSensor => SourcePresence::Absent,
            CpuTemperatureError::Panicked => SourcePresence::Present,
        }
    }
}
