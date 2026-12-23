use sottomano_surfaces::hover_cards::{
    hover_card_body::{Caption, Section, SectionBody, SectionContent, dictionary_table},
    latest_source_value::LatestSourceValue,
    value_cells::LabeledValue,
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::{
    BlockFilesystemDiscovery, BlockFilesystemDiscoverySource,
};

fn block_filesystem_discovery_section(discovery: &BlockFilesystemDiscovery) -> SectionBody {
    if discovery.filesystems.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no mounted block filesystems".into()),
        };
    }
    SectionBody::from(dictionary_table(discovery.filesystems.iter().map(
        |filesystem| {
            LabeledValue::new(
                filesystem.primary_mount_point().display().to_string(),
                filesystem.fs_type.clone(),
            )
        },
    )))
}

pub fn mount_discovery_section(
    discovery: &LatestSourceValue<BlockFilesystemDiscoverySource>,
) -> Section {
    discovery.section(block_filesystem_discovery_section)
}
