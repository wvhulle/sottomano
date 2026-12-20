use super::cpu_root_device;
use crate::system_protocol_clients::udev_device_attributes::DeviceAttributes;

pub(super) fn turbo_enabled() -> Option<bool> {
    cpu_root_device()?
        .attribute_text("intel_pstate/no_turbo")
        .map(|no_turbo| no_turbo != "1")
}
