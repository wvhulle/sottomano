use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::{
    SnapshotSource, disk_storage::block_filesystem_mounts::BlockFilesystemDiscovery,
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::group_indicator::{GroupIndicator, PanelVisibility};

pub(super) fn block_filesystem_discovery_indicator(
    discovery: &BlockFilesystemDiscovery,
) -> GroupIndicator<'_> {
    GroupIndicator::glyph_only(
        BlockFilesystemDiscovery::NAME,
        Phosphor::Folders(Weight::Regular).into(),
        IndicatorState {
            activity: Activity::On,
            severity: Severity::Normal,
        },
    )
    .with_panel_visibility(PanelVisibility::Hidden)
    .with_hover_card(Box::new(move |_| {
        block_filesystem_discovery_hover_card(discovery)
    }))
}

pub(super) fn block_filesystem_discovery_hover_card(
    discovery: &BlockFilesystemDiscovery,
) -> Vec<Section> {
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
