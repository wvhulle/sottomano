use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::KernelDevice;

use super::{
    HARD_DRIVES_GLYPH, PhysicalDiskSamples, PhysicalDriveGroup,
    disk_space_row::disk_space_indicator, drive_health_row::drive_health_alert,
};
use crate::group_indicators::{group_indicator::GroupIndicator, panel_node::NodeAlerts};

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

    pub(super) fn disk_space_headline<'view>(
        &self,
        disk: &'view KernelDevice,
        samples: &'view PhysicalDiskSamples,
    ) -> GroupIndicator<'view> {
        Self::wired_disk_space_indicator(
            disk,
            samples,
            samples.space.indicator(
                |held_snapshot| disk_space_indicator(held_snapshot, self.disk_marking(disk)),
                HARD_DRIVES_GLYPH.into(),
            ),
        )
        .with_headline_glyph(Phosphor::Cylinder(Weight::Regular).into())
    }
}
