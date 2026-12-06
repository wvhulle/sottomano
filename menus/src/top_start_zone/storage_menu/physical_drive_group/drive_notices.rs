use maud::html;
use sottomano_surfaces::{
    indicator_group_identity::IndicatorGroupFamily,
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::{
    desktop_notifications::spec_categories::NotificationCategory,
    disk_storage::block_filesystem_mounts::KernelDevice,
};
use sottomano_toml_config::Config;

use super::{HARD_DRIVES_GLYPH, PhysicalDriveGroup, disk_group_identity};
use crate::group_indicators::{
    group_notices::ShellNotice, indicator_group_interaction::IndicatorGroupInteraction,
};

impl PhysicalDriveGroup {
    pub(super) fn membership_notices(
        &self,
        baseline: &MemberBaseline<KernelDevice>,
        config: &Config,
    ) -> Vec<ShellNotice> {
        let Some(discovery) = self.discovery.get() else {
            return Vec::new();
        };
        let sounds = &config.panel_menus.storage.physical_drive.sounds;
        let current_disks: Vec<KernelDevice> = self.cards.keys().cloned().collect();
        let changes = membership_changes(baseline, &current_disks, |disk| disk.name.clone());
        let disk_notice = |disk: &KernelDevice, summary_text, category| {
            let drive_name = discovery
                .drive_models
                .get(disk)
                .map_or_else(|| disk.name.clone(), Clone::clone);
            ShellNotice::new(
                IndicatorGroupFamily::PhysicalDrive,
                HARD_DRIVES_GLYPH.into(),
                summary_text,
                category,
                IndicatorGroupInteraction::expand_group(disk_group_identity(disk)),
            )
            .with_body(html! { (drive_name) })
        };
        let appeared = changes.appeared.iter().map(|disk| {
            disk_notice(disk, "Drive connected", NotificationCategory::DeviceAdded)
                .with_sound(&sounds.appeared)
        });
        let disappeared = changes.disappeared.iter().map(|disk| {
            disk_notice(
                disk,
                "Drive disconnected",
                NotificationCategory::DeviceRemoved,
            )
            .with_sound(&sounds.disappeared)
        });
        appeared.chain(disappeared).collect()
    }
}
