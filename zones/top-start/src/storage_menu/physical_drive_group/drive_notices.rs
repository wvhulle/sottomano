use maud::html;
use sottomano_panel_nodes::{
    group_indicators::group_notices::ShellNotice, group_menus::group_menu_state::GroupMenuMessage,
};
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_key::IndicatorGroupFamily,
    menu_handles::menu_group_keys::StorageGroupKey,
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::KernelDevice;
use sottomano_toml_config::{Config, notification_categories::NotificationCategory};

use crate::storage_menu::StorageMenu;

impl StorageMenu {
    pub(in crate::storage_menu) fn drive_membership_notices(
        &self,
        baseline: &MemberBaseline<KernelDevice>,
        config: &Config,
    ) -> Vec<ShellNotice> {
        let Some(discovery) = self.block_discovery.get() else {
            return Vec::new();
        };
        let sounds = &config.panel_menus.storage.drive.sounds;
        let current_disks = self.drive_devices();
        let changes = membership_changes(baseline, &current_disks, |disk| disk.name.clone());
        let disk_notice = |disk: &KernelDevice, summary_text, category| {
            let drive_name = discovery
                .drive_models
                .get(disk)
                .map_or_else(|| disk.name.clone(), Clone::clone);
            ShellNotice::new(
                IndicatorGroupFamily::PhysicalDrive,
                Phosphor::HardDrives(Weight::Regular).into(),
                summary_text,
                category,
                GroupMenuMessage::expand_group(StorageGroupKey::Drive(disk.clone()).into()),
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
