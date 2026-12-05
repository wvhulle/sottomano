use chrono::Locale;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity},
};
use sottomano_system_readings::disk_storage::{
    block_filesystem_mounts::KernelDevice, disk_io_activity::DiskActivity,
    whole_disk_space_occupancy::DiskSpaceOccupancy,
};

use super::{
    DriveMessage, HARD_DRIVES_GLYPH, PhysicalDiskSamples, PhysicalDriveGroup,
    disk_space_indicator::disk_space_indicator, drive_health_indicator::drive_health_alert,
};
use crate::{
    group_indicators::{
        group_indicator::GroupIndicator, indicator_group_content::IndicatorGroupContent,
        panel_node::NodeAlerts,
    },
    panel_menus::menu_routing::PanelMenusMessage,
};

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

    pub(super) fn disk_group<'view>(
        &'view self,
        disk: &'view KernelDevice,
        samples: &'view PhysicalDiskSamples,
        locale: Locale,
    ) -> IndicatorGroupContent<'view> {
        let headline_indicator = self.disk_space_headline(disk, samples);
        let indicator_rows = move || {
            [
                self.disk_space_rows(disk, samples),
                Self::bcachefs_member_rows(disk, samples, locale),
                Self::drive_health_rows(disk, samples),
                Self::disk_activity_rows(disk, samples),
                Self::disk_transfer_rows(disk, samples),
            ]
            .into_iter()
            .flatten()
            .collect()
        };
        IndicatorGroupContent::expandable_instance(
            disk_group_identity(disk),
            self.disk_group_title(disk),
            headline_indicator,
            indicator_rows,
        )
        .with_sources(move |_| {
            snapshot_subscription::<DiskSpaceOccupancy>(self.occupancy_inputs(disk))
                .with(disk.clone())
                .map(|(disk, sample)| DriveMessage::DiskSpace(disk, Box::new(sample)))
                .map(PanelMenusMessage::from)
        })
        .with_row_sources(move |_| {
            snapshot_subscription::<DiskActivity>(disk.clone())
                .with(disk.clone())
                .map(|(disk, sample)| DriveMessage::DiskActivity(disk, sample))
                .map(PanelMenusMessage::from)
        })
    }

    fn disk_space_headline<'view>(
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
