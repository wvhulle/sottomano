use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::SnapshotDeletion, mounted_filesystem_usage::Filesystem,
};

use super::{MountedFilesystem, StorageInteraction, StorageSource, StorageSpaceGroup};
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::storage_menu::storage_space_group::MountedFilesystemNode,
};

struct SnapshotDeletionIndicator;

impl SnapshotDeletionIndicator {
    fn indicator<'indicator>() -> GroupIndicator<'indicator> {
        GroupIndicator::glyph_only("Snapshot deletion", Phosphor::Trash(Weight::Regular).into())
            .with_readout(IndicatorReadout {
                label: ReadoutLabel::Labeled("in progress".to_owned()),
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(|_| Self::hover_card()))
    }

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

impl StorageSpaceGroup {
    pub(super) fn snapshot_deletion_rows(
        filesystem: &MountedFilesystem,
    ) -> Vec<GroupIndicator<'_>> {
        if let Some(usage) = filesystem.usage.get()
            && let Filesystem::Bcachefs(space) = &usage.filesystem
            && space.snapshot_deletion == SnapshotDeletion::Running
        {
            vec![Self::snapshot_deletion_indicator(filesystem)]
        } else {
            Vec::new()
        }
    }

    fn snapshot_deletion_indicator(filesystem: &MountedFilesystem) -> GroupIndicator<'_> {
        SnapshotDeletionIndicator::indicator()
            .with_hover_card(Box::new(move |_| {
                filesystem
                    .usage
                    .hover_card_with(SnapshotDeletionIndicator::hover_card())
            }))
            .refreshed_by(StorageInteraction::Refresh(StorageSource::Usage(
                filesystem.mount.primary_mount_point().to_path_buf(),
            )))
    }
}

pub struct SnapshotDeletionRow<'model> {
    pub group: MountedFilesystemNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SnapshotDeletionRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
