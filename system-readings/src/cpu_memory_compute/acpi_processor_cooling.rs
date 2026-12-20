use std::{collections::HashMap, fs, path::PathBuf};

use udev::Device;

use crate::system_protocol_clients::{
    udev_device_attributes::DeviceAttributes, udev_device_events::subsystem_devices,
};

const THERMAL_SUBSYSTEM: &str = "thermal";
const PROCESSOR_COOLING_TYPE: &str = "Processor";

#[derive(Debug, Clone, Copy)]
pub(super) struct CoolingLevel {
    pub level: u64,
    pub deepest: u64,
}

pub(super) struct ProcessorCoolingDevices {
    by_firmware_node: HashMap<PathBuf, CoolingLevel>,
}

impl ProcessorCoolingDevices {
    pub(super) fn detect() -> Self {
        Self {
            by_firmware_node: subsystem_devices(THERMAL_SUBSYSTEM)
                .inspect_err(|enumeration_failure| {
                    tracing::warn!(error = %enumeration_failure, "processor cooling: cannot enumerate thermal devices");
                })
                .ok()
                .unwrap_or_default()
                .into_iter()
                .filter(|device| {
                    device
                        .sysname()
                        .to_str()
                        .is_some_and(|name| name.starts_with("cooling_device"))
                })
                .filter(|device| {
                    device.attribute_text("type").as_deref() == Some(PROCESSOR_COOLING_TYPE)
                })
                .filter_map(|device| {
                    Some((
                        device.parent()?.syspath().to_path_buf(),
                        CoolingLevel {
                            level: device.parsed_attribute("cur_state")?,
                            deepest: device.parsed_attribute("max_state")?,
                        },
                    ))
                })
                .collect(),
        }
    }

    pub(super) fn engaged_on(&self, core: &Device) -> Option<CoolingLevel> {
        fs::canonicalize(core.syspath().join("firmware_node"))
            .inspect_err(|resolve_failure| {
                tracing::debug!(core = %core.syspath().display(), error = %resolve_failure, "processor cooling: cannot resolve firmware node");
            })
            .ok()
            .and_then(|node| self.by_firmware_node.get(&node).copied())
            .filter(|cooling| cooling.level > 0)
    }
}
