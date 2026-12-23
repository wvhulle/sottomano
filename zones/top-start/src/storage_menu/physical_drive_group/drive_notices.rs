use maud::html;
use sottomano_panel_nodes::{
    group_indicators::group_notices::ShellNotice, group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::IndicatorGroupFamily,
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::{
    BlockFilesystemDiscoverySource, KernelDevice,
};
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

use super::{HARD_DRIVES_GLYPH, PhysicalDriveGroup, disk_group_identity};

impl PhysicalDriveGroup {
    pub(super) fn membership_notices(
        &self,
        discovery: &LatestSourceValue<BlockFilesystemDiscoverySource>,
        baseline: &MemberBaseline<KernelDevice>,
        config: &Config,
    ) -> Vec<ShellNotice> {
        let Some(discovery) = discovery.get() else {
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
                GroupMenuMessage::expand_group(disk_group_identity(disk)),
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
