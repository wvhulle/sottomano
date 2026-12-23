use std::time::Duration;

use futures::Stream;
use sottomano_toml_config::{
    panel_menus::hardware_menu::temperature_sensors::{
        SensorChoice, SensorConfig, ThresholdOverrides,
    },
    severity::Severity,
};
use udev::Device;
use uom::si::f64::ThermodynamicTemperature;

use super::{
    bcachefs_filesystem_space::BcachefsFilesystem,
    block_filesystem_mounts::{BlockFilesystemDiscovery, FilesystemMount, KernelDevice},
    btrfs_filesystem_space::BtrfsFilesystem,
    filesystem_device_errors::DeviceErrors,
};
use crate::{
    PolledSource, ReadCadence, Source,
    blocking_background_work::blocking_poll,
    cpu_memory_compute::{
        hwmon_temperature_sensors::{ChosenSensors, HwmonChip, LimitKind},
        temperature_thresholds::{TemperatureThresholds, ThresholdBasis, celsius},
    },
    host_machine_identity::udev_hardware_identity::{
        DeviceIdentity, ParentPciVendor, pci_parent_vendor,
    },
    source_loops::poll_loop,
    system_protocol_clients::sysfs_attribute_reads::FileReadError,
};

const DRIVE_HEALTH_POLLING: Duration = Duration::from_secs(60);

const COMPOSITE_LABEL: &str = "Composite";
const UNREPORTED_WARNING_CELSIUS: f64 = 60.0;
const UNREPORTED_CRITICAL_CELSIUS: f64 = 70.0;

#[derive(Debug, Clone, PartialEq)]
pub struct DriveHealth {
    pub device_name: String,
    pub identity: DeviceIdentity,
    pub pci_vendor: ParentPciVendor,
    pub temperature: DriveTemperature,
    pub overrides: ThresholdOverrides,
    pub errors: Vec<DeviceErrors>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DriveHealthSource {
    pub disk: KernelDevice,
    pub sensor: SensorConfig,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DriveTemperature {
    Reported {
        current: ThermodynamicTemperature,
        warning: DriveSensorLimit,
        critical: DriveSensorLimit,
    },
    Unreported(MissingSensor),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DriveSensorLimit {
    Reported(ThermodynamicTemperature),
    Unreported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingSensor {
    DrivetempNotLoaded,
    NotExposed,
}

impl DriveHealth {
    #[must_use]
    pub fn temperature_level(&self) -> Severity {
        match self.temperature {
            DriveTemperature::Reported { current, .. } => {
                self.temperature_thresholds().level(current)
            }
            DriveTemperature::Unreported(_) => Severity::Normal,
        }
    }

    #[must_use]
    pub fn temperature_thresholds(&self) -> TemperatureThresholds {
        let (warning_limit, critical_limit) = match self.temperature {
            DriveTemperature::Reported {
                warning, critical, ..
            } => (warning, critical),
            DriveTemperature::Unreported(_) => {
                (DriveSensorLimit::Unreported, DriveSensorLimit::Unreported)
            }
        };
        let (critical, basis) = match critical_limit {
            DriveSensorLimit::Reported(critical) => (critical, ThresholdBasis::Reported),
            DriveSensorLimit::Unreported => (
                celsius(UNREPORTED_CRITICAL_CELSIUS),
                ThresholdBasis::Assumed,
            ),
        };
        TemperatureThresholds {
            warning: match warning_limit {
                DriveSensorLimit::Reported(warning) => warning,
                DriveSensorLimit::Unreported => celsius(UNREPORTED_WARNING_CELSIUS),
            },
            critical,
            basis,
        }
        .overridden_by(self.overrides)
    }
}

impl DriveTemperature {
    #[must_use]
    pub fn current(&self) -> Option<ThermodynamicTemperature> {
        match self {
            DriveTemperature::Reported { current, .. } => Some(*current),
            DriveTemperature::Unreported(_) => None,
        }
    }
}

impl Source for DriveHealthSource {
    type Value = DriveHealth;
    type SourceError = FileReadError;

    const NAME: &'static str = "Drive health";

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

impl PolledSource for DriveHealthSource {
    const POLL_PERIOD: Duration = DRIVE_HEALTH_POLLING;

    type PollState = ();

    async fn poll(&self, _poll_state: &mut ()) -> Result<DriveHealth, Self::SourceError> {
        let source = self.clone();
        blocking_poll(move || read_drive_health(&source)).await
    }
}

fn read_drive_health(source: &DriveHealthSource) -> Result<DriveHealth, FileReadError> {
    let disk = &source.disk;
    let controller = disk.device().and_then(|device| device.parent());
    let discovery = BlockFilesystemDiscovery::read_mountinfo()?;
    let sensor_choice = if discovery.root_disks().contains(disk) {
        source.sensor.sensor.clone()
    } else {
        SensorChoice::Automatic
    };
    let errors = discovery
        .filesystems
        .iter()
        .filter(|filesystem| filesystem.whole_disks().contains(disk))
        .map(|filesystem| errors_on_disk(filesystem, disk))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect();
    Ok(DriveHealth {
        device_name: disk.name.clone(),
        identity: controller
            .as_ref()
            .map(DeviceIdentity::read_drive_controller)
            .unwrap_or_default(),
        pci_vendor: controller
            .as_ref()
            .map_or(ParentPciVendor::Unidentified, pci_parent_vendor),
        temperature: DriveTemperature::read(
            &sensor_choice,
            disk,
            controller
                .as_ref()
                .map(HwmonChip::device_chips)
                .unwrap_or_default(),
        ),
        overrides: source.sensor.overrides(),
        errors,
    })
}

fn errors_on_disk(
    filesystem: &FilesystemMount,
    disk: &KernelDevice,
) -> Result<Vec<DeviceErrors>, FileReadError> {
    match filesystem.fs_type.as_str() {
        "btrfs" => Ok(vec![
            BtrfsFilesystem::containing(&filesystem.devices)?.device_errors()?,
        ]),
        "bcachefs" => {
            let bcachefs = BcachefsFilesystem::containing(&filesystem.devices)?;
            filesystem
                .devices
                .iter()
                .filter(|partition| &partition.whole_disk() == disk)
                .map(|partition| bcachefs.device_errors(partition))
                .collect()
        }
        _ => Ok(Vec::new()),
    }
}

impl DriveTemperature {
    fn read(choice: &SensorChoice, disk: &KernelDevice, controller_chips: Vec<HwmonChip>) -> Self {
        let candidates = match choice {
            SensorChoice::Automatic => controller_chips
                .into_iter()
                .map(|chip| ChosenSensors {
                    sensors: chip.temperature_sensors(),
                    chip,
                })
                .collect(),
            SensorChoice::Chip { .. } => HwmonChip::chosen(choice),
        };
        candidates
            .iter()
            .find_map(Self::read_chosen_sensors)
            .unwrap_or_else(|| DriveTemperature::Unreported(MissingSensor::diagnose_disk(disk)))
    }

    fn read_chosen_sensors(chosen: &ChosenSensors) -> Option<Self> {
        let sensor = chosen
            .sensors
            .iter()
            .find(|sensor| sensor.label == COMPOSITE_LABEL)
            .or_else(|| chosen.sensors.first())?;
        Some(DriveTemperature::Reported {
            current: chosen.chip.temperature(sensor)?,
            warning: chosen
                .chip
                .limit(sensor, LimitKind::Max)
                .map_or(DriveSensorLimit::Unreported, DriveSensorLimit::Reported),
            critical: chosen
                .chip
                .limit(sensor, LimitKind::Crit)
                .map_or(DriveSensorLimit::Unreported, DriveSensorLimit::Reported),
        })
    }
}

impl MissingSensor {
    fn diagnose_disk(disk: &KernelDevice) -> Self {
        let is_scsi_disk = disk.name.starts_with("sd");
        if is_scsi_disk
            && Device::from_subsystem_sysname("module".to_owned(), "drivetemp".to_owned()).is_err()
        {
            MissingSensor::DrivetempNotLoaded
        } else {
            MissingSensor::NotExposed
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriveIoErrors {
    pub errors: Vec<DeviceErrors>,
}

impl From<&DriveHealth> for DriveIoErrors {
    fn from(health: &DriveHealth) -> Self {
        DriveIoErrors {
            errors: health.errors.clone(),
        }
    }
}
