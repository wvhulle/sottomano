use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::SnapshotDeletion,
    mounted_filesystem_usage::{Filesystem, FilesystemUsage},
};
use sottomano_toml_config::Config;

use super::{MountedFilesystem, StorageInteraction, StorageSource};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::storage_menu::storage_space_group::StorageMessage,
};

struct SnapshotDeletionIndicator;

impl SnapshotDeletionIndicator {
    fn hover_card() -> Vec<Section> {
        vec![Section::new(
            "Status",
            dictionary_table([
                LabeledValue::new("Snapshot deletion", "in progress"),
                LabeledValue::new("Free space", "grows as it finishes"),
            ]),
        )]
    }
}

pub struct SnapshotDeletionState<'model> {
    pub filesystem: &'model MountedFilesystem,
}

impl<'model> PanelNode<'model> for SnapshotDeletionState<'model> {
    type Message = StorageMessage;
    type Interaction = StorageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("Snapshot deletion")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Trash(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.filesystem
            .usage
            .hover_card_with(SnapshotDeletionIndicator::hover_card())
    }
}

impl<'model> Indicator<'model> for SnapshotDeletionState<'model> {
    type Reading = FilesystemUsage;

    fn reading(&self) -> Held<'model, FilesystemUsage> {
        Held::from(&self.filesystem.usage).unlisted_while_absent()
    }

    fn listed(&self, usage: &'model FilesystemUsage) -> Presence {
        match &usage.filesystem {
            Filesystem::Bcachefs(space) if space.snapshot_deletion == SnapshotDeletion::Running => {
                Presence::Listed
            }
            _ => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        _usage: &'model FilesystemUsage,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled("in progress".to_owned()),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<StorageMessage, StorageInteraction> {
        Refresh::Interaction(StorageInteraction::Refresh(StorageSource::Usage(
            self.filesystem.mount.primary_mount_point().to_path_buf(),
        )))
    }
}
