use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, SectionWidget, dictionary_table},
    value_cells::LabeledValue,
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::BlockFilesystemDiscovery;

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

fn block_filesystem_discovery_hover_card(discovery: &BlockFilesystemDiscovery) -> Section {
    if discovery.filesystems.is_empty() {
        return Section::new(SectionWidget::paragraph("no mounted block filesystems"));
    }
    Section::new(dictionary_table(discovery.filesystems.iter().map(
        |filesystem| {
            LabeledValue::new(
                filesystem.primary_mount_point().display().to_string(),
                filesystem.fs_type.clone(),
            )
        },
    )))
}

pub fn mount_discovery_sections(
    discovery: &SubscribedSnapshot<BlockFilesystemDiscovery>,
) -> Section {
    discovery.section(block_filesystem_discovery_hover_card)
}
