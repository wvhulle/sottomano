use sottomano_system_readings::{
    cpu_memory_compute::amd_x3d_cache_preference::{MODE_ATTRIBUTE, X3dCachePreference},
    system_protocol_clients::sysfs_attribute_reads::{FileReadError, KernelReportError},
};

pub fn write_x3d_cache_preference(preference: X3dCachePreference) -> Result<(), FileReadError> {
    let mut mode_device =
        X3dCachePreference::mode_device().ok_or(KernelReportError::X3dCacheModeAbsent)?;
    mode_device
        .set_attribute_value(MODE_ATTRIBUTE, preference.stored_name())
        .map_err(|write_failure| FileReadError::Udev(write_failure.kind()))
}
