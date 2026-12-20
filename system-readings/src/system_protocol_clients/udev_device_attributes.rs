use std::{fmt::Display, str::FromStr};

use udev::Device;
use uom::si::{f64::Frequency, frequency::kilohertz};

use crate::host_machine_identity::udev_hardware_identity::{HardwareText, reported};

pub trait DeviceAttributes {
    fn attribute_text(&self, attribute: &str) -> Option<String>;

    fn parsed_attribute<Value>(&self, attribute: &str) -> Option<Value>
    where
        Value: FromStr,
        Value::Err: Display;

    fn kilohertz_attribute(&self, attribute: &str) -> Option<Frequency>;

    fn hardware_text(&self, attribute: &str) -> HardwareText;

    fn hexadecimal_id(&self, attribute: &str) -> Option<u16>;
}

impl DeviceAttributes for Device {
    fn attribute_text(&self, attribute: &str) -> Option<String> {
        let attribute_value = self.attribute_value(attribute)?;
        let Some(attribute_text) = attribute_value.to_str() else {
            tracing::debug!(device = %self.syspath().display(), %attribute, "udev: attribute is not utf-8");
            return None;
        };
        Some(attribute_text.trim().to_owned())
    }

    fn parsed_attribute<Value>(&self, attribute: &str) -> Option<Value>
    where
        Value: FromStr,
        Value::Err: Display,
    {
        let attribute_text = self.attribute_text(attribute)?;
        attribute_text
            .parse()
            .inspect_err(|parse_failure| {
                tracing::warn!(device = %self.syspath().display(), %attribute, ?attribute_text, error = %parse_failure, "udev: attribute is not a number");
            })
            .ok()
    }

    fn kilohertz_attribute(&self, attribute: &str) -> Option<Frequency> {
        self.parsed_attribute::<f64>(attribute)
            .map(Frequency::new::<kilohertz>)
    }

    fn hardware_text(&self, attribute: &str) -> HardwareText {
        self.attribute_text(attribute)
            .map_or(HardwareText::Unreported, |raw| reported(&raw))
    }

    fn hexadecimal_id(&self, attribute: &str) -> Option<u16> {
        let digits = self.attribute_text(attribute)?;
        u16::from_str_radix(digits.strip_prefix("0x").unwrap_or(&digits), 16)
            .inspect_err(|parse_failure| {
                tracing::warn!(?digits, device = %self.syspath().display(), %attribute, error = %parse_failure, "udev: invalid hexadecimal id");
            })
            .ok()
    }
}
