use sottomano_surfaces::hover_cards::{
    hover_card_body::{Section, dictionary_table},
    value_cells::LabeledValue,
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::BlockFilesystemDiscovery;

use crate::group_indicators::subscribed_snapshot::SubscribedSnapshot;

fn block_filesystem_discovery_hover_card(discovery: &BlockFilesystemDiscovery) -> Vec<Section> {
    if discovery.filesystems.is_empty() {
        return Vec::new();
    }
    vec![Section::new(
        "Mount points",
        dictionary_table(discovery.filesystems.iter().map(|filesystem| {
            LabeledValue::new(
                filesystem.primary_mount_point().display().to_string(),
                filesystem.fs_type.clone(),
            )
        })),
    )]
}

pub fn mount_discovery_sections(
    discovery: &SubscribedSnapshot<BlockFilesystemDiscovery>,
) -> Vec<Section> {
    discovery.sections_described_by(block_filesystem_discovery_hover_card)
}
