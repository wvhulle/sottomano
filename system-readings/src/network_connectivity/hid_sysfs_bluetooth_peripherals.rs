use udev::{Device, Enumerator};

use crate::{
    battery_power_profiles::upower_battery_state::ChargeStatus,
    system_protocol_clients::{
        udev_device_attributes::DeviceAttributes, udev_device_events::subsystem_devices,
    },
};

const HID_SUBSYSTEM: &str = "hid";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceBattery {
    Unreported,
    Reported {
        level_percent: u8,
        charging: ChargeStatus,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidPeripheral {
    pub kernel_device: String,
    pub battery: DeviceBattery,
}

impl DeviceBattery {
    #[must_use]
    pub fn or_else(self, fallback: impl FnOnce() -> DeviceBattery) -> DeviceBattery {
        match self {
            DeviceBattery::Reported { .. } => self,
            DeviceBattery::Unreported => fallback(),
        }
    }

    #[must_use]
    fn read_power_supply(supply: &Device) -> Self {
        let Some(capacity) = supply.parsed_attribute::<i64>("capacity") else {
            return DeviceBattery::Unreported;
        };
        DeviceBattery::Reported {
            level_percent: u8::try_from(capacity.clamp(0, 100))
                .expect("a percentage clamped to 0..=100 fits a byte"),
            charging: supply
                .attribute_text("status")
                .as_deref()
                .map_or(ChargeStatus::Unreported, ChargeStatus::from),
        }
    }

    fn read_hid_device(hid_device: &Device) -> Self {
        let supplies = Enumerator::new().and_then(|mut enumerator| {
            enumerator.match_subsystem("power_supply")?;
            enumerator.match_parent(hid_device)?;
            Ok(enumerator.scan_devices()?.collect::<Vec<Device>>())
        });
        supplies
            .inspect_err(|enumeration_failure| {
                tracing::debug!(hid_device = %hid_device.syspath().display(), error = %enumeration_failure, "hid: cannot enumerate power supplies");
            })
            .ok()
            .unwrap_or_default()
            .iter()
            .map(DeviceBattery::read_power_supply)
            .find(|battery| matches!(battery, DeviceBattery::Reported { .. }))
            .unwrap_or(DeviceBattery::Unreported)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HidBus {
    Usb,
    Bluetooth,
    Other,
}

impl From<&Device> for HidBus {
    fn from(hid_device: &Device) -> Self {
        let bus_code = hid_device
            .sysname()
            .to_str()
            .and_then(|name| name.split_once(':'))
            .map(|(bus_code, _)| bus_code);
        match bus_code {
            Some("0003") => HidBus::Usb,
            Some("0005") => HidBus::Bluetooth,
            _ => HidBus::Other,
        }
    }
}

#[must_use]
pub fn hid_peripherals_with_address(hardware_address: &str) -> Vec<HidPeripheral> {
    subsystem_devices(HID_SUBSYSTEM)
        .inspect_err(|enumeration_failure| {
            tracing::warn!(error = %enumeration_failure, "hid: cannot enumerate devices");
        })
        .ok()
        .unwrap_or_default()
        .iter()
        .filter(|hid_device| HidBus::from(*hid_device) == HidBus::Bluetooth)
        .filter(|hid_device| {
            hid_device
                .property_value("HID_UNIQ")
                .and_then(|unique| unique.to_str())
                .is_some_and(|unique| unique.eq_ignore_ascii_case(hardware_address))
        })
        .filter_map(|hid_device| {
            Some(HidPeripheral {
                kernel_device: format!("+hid:{}", hid_device.sysname().to_str()?),
                battery: DeviceBattery::read_hid_device(hid_device),
            })
        })
        .collect()
}
