use std::fmt::{Display, Formatter, Result as FmtResult};

use futures::Stream;

use crate::{
    ReadCadence, ReadOnceSource, Source, SourcePresence,
    blocking_background_work::{Panicked, blocking_poll},
    host_machine_identity::{
        hostname1_os_identity::MachineInfo,
        udev_hardware_identity::{
            CpuModel, MemorySlotModule, UdevProperties, memory_slot_modules::memory_modules,
        },
    },
    source_loops::read_once_loop,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostHardware {
    pub cpu: CpuModel,
    pub memory: Vec<MemorySlotModule>,
    pub machine: MachineInfo,
}

#[derive(Debug, Clone)]
pub enum HostHardwareError {
    HostnamedUnreadable(zbus::Error),
    Panicked,
}

impl From<zbus::Error> for HostHardwareError {
    fn from(error: zbus::Error) -> Self {
        Self::HostnamedUnreadable(error)
    }
}

impl From<Panicked> for HostHardwareError {
    fn from(Panicked: Panicked) -> Self {
        Self::Panicked
    }
}

impl Display for HostHardwareError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::HostnamedUnreadable(error) => {
                write!(formatter, "cannot read hostnamed: {error}")
            }
            Self::Panicked => write!(formatter, "hardware read panicked"),
        }
    }
}

#[derive(Debug, Clone, Hash)]
pub struct HostHardwareSource {
    pub system_bus: SystemBus,
}

impl Source for HostHardwareSource {
    type Value = HostHardware;
    type SourceError = HostHardwareError;

    const NAME: &'static str = "Host hardware";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        read_once_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::ReadOnce
    }
}

impl ReadOnceSource for HostHardwareSource {
    async fn read_once(&self) -> Result<HostHardware, Self::SourceError> {
        let system_bus = self.system_bus.clone();
        (HostHardware::read(system_bus)).await
    }
}

impl HostHardware {
    async fn read(system_bus: SystemBus) -> Result<Self, HostHardwareError> {
        let machine = MachineInfo::read(&system_bus.connection).await?;
        blocking_poll(move || {
            Ok(HostHardware {
                cpu: CpuModel::current(),
                memory: memory_modules(&UdevProperties::dmi()),
                machine,
            })
        })
        .await
    }
}

impl From<HostHardwareError> for SourcePresence {
    fn from(_failure: HostHardwareError) -> Self {
        SourcePresence::Present
    }
}
