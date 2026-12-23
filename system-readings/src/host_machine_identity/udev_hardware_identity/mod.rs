mod cpu_cache_levels;
mod cpu_model_identity;
mod host_hardware_snapshot;
mod memory_slot_modules;

use std::{
    collections::HashMap,
    fmt::{Display, Formatter, Result as FmtResult},
    io,
    iter::successors,
};

pub use cpu_cache_levels::{
    CacheInstances, CacheKind, CacheLevel, CachePosition, UnknownCacheKind,
};
pub use cpu_model_identity::{CpuArchitecture, CpuCoreCounts, CpuIdentity, CpuModel, CpuVendor};
pub use host_hardware_snapshot::{HostHardware, HostHardwareError, HostHardwareSource};
pub use memory_slot_modules::{MemoryModule, MemorySlotModule, MemoryTransferRate};
use udev::Device;

use crate::system_protocol_clients::udev_device_attributes::DeviceAttributes;

const FIRMWARE_PLACEHOLDERS: [&str; 9] = [
    "",
    "Not Specified",
    "Unknown",
    "None",
    "N/A",
    "Default string",
    "To Be Filled By O.E.M.",
    "System Product Name",
    "0000",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum HardwareText {
    Reported(String),
    #[default]
    Unreported,
}

fn firmware_placeholder(trimmed: &str) -> bool {
    FIRMWARE_PLACEHOLDERS
        .iter()
        .any(|placeholder| placeholder.eq_ignore_ascii_case(trimmed))
}

#[must_use]
pub fn reported(raw: &str) -> HardwareText {
    let trimmed = raw.trim();
    if firmware_placeholder(trimmed) {
        HardwareText::Unreported
    } else {
        HardwareText::Reported(trimmed.to_owned())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UdevProperties {
    properties_by_key: HashMap<String, String>,
}

impl UdevProperties {
    fn looked_up(device_lookup: io::Result<Device>) -> Self {
        device_lookup
            .inspect_err(|lookup_failure| {
                tracing::debug!(error = %lookup_failure, "udev properties: device not found");
            })
            .ok()
            .map_or_else(Self::default, |device| Self {
                properties_by_key: device
                    .properties()
                    .filter_map(|property| {
                        Some((
                            property.name().to_str()?.to_owned(),
                            property.value().to_str()?.to_owned(),
                        ))
                    })
                    .collect(),
            })
    }

    #[must_use]
    pub fn dmi() -> Self {
        Self::looked_up(Device::from_subsystem_sysname(
            "dmi".to_owned(),
            "id".to_owned(),
        ))
    }

    #[must_use]
    pub fn value(&self, key: &str) -> Option<String> {
        let trimmed = self.properties_by_key.get(key)?.trim();
        (!firmware_placeholder(trimmed)).then(|| trimmed.to_owned())
    }

    #[must_use]
    pub fn text(&self, key: &str) -> HardwareText {
        self.properties_by_key
            .get(key)
            .map_or(HardwareText::Unreported, |raw| reported(raw))
    }
}

impl From<&Device> for UdevProperties {
    fn from(device: &Device) -> Self {
        Self::looked_up(Ok(device.clone()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BusId {
    Pci { vendor: u16, device: u16 },
    Usb { vendor: u16, product: u16 },
}

impl BusId {
    fn read(device: &Device) -> Option<Self> {
        match device.subsystem()?.to_str()? {
            "pci" => Some(BusId::Pci {
                vendor: device.hexadecimal_id("vendor")?,
                device: device.hexadecimal_id("device")?,
            }),
            "usb" => Some(BusId::Usb {
                vendor: device.hexadecimal_id("idVendor")?,
                product: device.hexadecimal_id("idProduct")?,
            }),
            _ => None,
        }
    }

    #[must_use]
    pub fn lookup_url(self) -> String {
        match self {
            BusId::Pci { vendor, device } => {
                format!("https://pci-ids.ucw.cz/read/PC/{vendor:04x}/{device:04x}")
            }
            BusId::Usb { vendor, product } => {
                format!("https://usb-ids.gowdy.us/read/UD/{vendor:04x}/{product:04x}")
            }
        }
    }

    #[must_use]
    pub fn bus_name(self) -> &'static str {
        match self {
            BusId::Pci { .. } => "PCI ID",
            BusId::Usb { .. } => "USB ID",
        }
    }
}

impl Display for BusId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            BusId::Pci { vendor, device } => write!(formatter, "{vendor:04x}:{device:04x}"),
            BusId::Usb { vendor, product } => write!(formatter, "{vendor:04x}:{product:04x}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParentPciVendor {
    Identified { vendor_code: u16 },
    Unidentified,
}

pub(crate) fn pci_parent_vendor(device: &Device) -> ParentPciVendor {
    let Some(parent) = device.parent().filter(|parent| {
        parent
            .subsystem()
            .is_some_and(|subsystem| subsystem == "pci")
    }) else {
        return ParentPciVendor::Unidentified;
    };
    parent
        .hexadecimal_id("vendor")
        .map_or(ParentPciVendor::Unidentified, |vendor_code| {
            ParentPciVendor::Identified { vendor_code }
        })
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceIdentity {
    pub vendor: HardwareText,
    pub model: HardwareText,
    pub serial: HardwareText,
    pub revision: HardwareText,
}

impl DeviceIdentity {
    #[must_use]
    pub fn read_drive_controller(controller: &Device) -> Self {
        DeviceIdentity {
            vendor: HardwareText::Unreported,
            model: controller.hardware_text("model"),
            serial: controller.hardware_text("serial"),
            revision: match controller.hardware_text("firmware_rev") {
                HardwareText::Unreported => controller.hardware_text("rev"),
                firmware_revision @ HardwareText::Reported(_) => firmware_revision,
            },
        }
    }

    #[must_use]
    pub fn read_power_supply(supply: &Device) -> Self {
        DeviceIdentity {
            vendor: supply.hardware_text("manufacturer"),
            model: supply.hardware_text("model_name"),
            serial: supply.hardware_text("serial_number"),
            revision: HardwareText::Unreported,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adapter {
    pub identity: DeviceIdentity,
    pub bus_id: BusId,
    pub driver: KernelDriver,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KernelDriver {
    Bound(String),
    Unbound,
}

impl Adapter {
    #[must_use]
    pub fn read_device(function: &Device) -> Option<Self> {
        let bus_device = successors(Some(function.clone()), Device::parent)
            .find(|ancestor| BusId::read(ancestor).is_some())?;
        let bus_id = BusId::read(&bus_device)?;
        let properties = UdevProperties::from(&bus_device);
        Some(Adapter {
            identity: DeviceIdentity {
                vendor: properties.text("ID_VENDOR_FROM_DATABASE"),
                model: properties.text("ID_MODEL_FROM_DATABASE"),
                serial: HardwareText::Unreported,
                revision: HardwareText::Unreported,
            },
            bus_id,
            driver: function
                .driver()
                .and_then(|driver| driver.to_str())
                .map_or(KernelDriver::Unbound, |driver| {
                    KernelDriver::Bound(driver.to_owned())
                }),
        })
    }

    #[must_use]
    pub fn read_net_interface(interface: &str) -> Option<Self> {
        let net_device = Device::from_subsystem_sysname("net".to_owned(), interface.to_owned())
            .inspect_err(|lookup_failure| {
                tracing::debug!(%interface, error = %lookup_failure, "hardware identity: interface not found");
            })
            .ok()?;
        Self::read_device(&net_device.parent()?)
    }
}
