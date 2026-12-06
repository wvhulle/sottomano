use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::KernelDevice;

use super::{PhysicalDriveGroup, drive_health::drive_health_alert};
use crate::group_indicators::panel_node::NodeAlerts;

pub(super) fn disk_group_identity(disk: &KernelDevice) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity::durable(IndicatorGroupFamily::PhysicalDrive, disk.name.clone())
}

impl PhysicalDriveGroup {
    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.disks
            .iter()
            .filter_map(|(disk, samples)| {
                let health = samples.drive_health.get()?;
                Some(drive_health_alert(health).node_alerts(
                    disk_group_identity(disk),
                    locale,
                    clock,
                ))
            })
            .collect()
    }
}
