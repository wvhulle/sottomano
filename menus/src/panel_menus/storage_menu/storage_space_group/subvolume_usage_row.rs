use bytesize::ByteSize;
use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::disk_storage::{
    bcachefs_subvolume_usage::{BcachefsSubvolume, BcachefsSubvolumeUsage, SubvolumeMount},
    mounted_filesystem_usage::MountAccess,
};
use uom::si::f64::Ratio;

use super::{
    MountedFilesystem, SUBVOLUME_USAGE_GLYPH, StorageInteraction, StorageSource, StorageSpaceGroup,
};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::storage_menu::storage_space_group::MountedFilesystemNode,
};

pub(super) struct SubvolumeUsageIndicator<'view> {
    pub subvolume: &'view BcachefsSubvolume,
    pub pool_total: ByteSize,
}

impl SubvolumeUsageIndicator<'_> {
    fn pool_share(&self) -> Ratio {
        if self.pool_total == ByteSize::default() {
            return percent_fill(0);
        }
        let whole_percent =
            self.subvolume.used.as_u64() as f64 * 100.0 / self.pool_total.as_u64() as f64;
        percent_fill(whole_percent.round().min(100.0) as i64)
    }
}

impl<'view> SubvolumeUsageIndicator<'view> {
    pub(super) fn indicator(self, locale: Locale) -> GroupIndicator<'view> {
        GroupIndicator::glyph_only(
            self.subvolume.path.display().to_string(),
            Phosphor::FolderSimple(Weight::Regular).into(),
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(
                Quantity::size(self.subvolume.used).localized_text(locale),
            ),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        let mounted_at = self
            .subvolume
            .mounts
            .iter()
            .map(mount_description)
            .collect::<Vec<_>>()
            .join("  ");
        let snapshot_entries = (self.subvolume.snapshot_count > 0)
            .then(|| {
                [
                    LabeledValue::new("Snapshots", self.subvolume.snapshot_count.to_string()),
                    LabeledValue::new(
                        "Only in snapshots",
                        Quantity::size(self.subvolume.only_in_snapshots),
                    ),
                ]
            })
            .into_iter()
            .flatten();
        vec![Section::new(
            "Usage",
            dictionary_table(
                [
                    LabeledValue::new("Subvolume", self.subvolume.path.display().to_string()),
                    LabeledValue::new("Mounted at", mounted_at),
                    LabeledValue::new("Used", Quantity::size(self.subvolume.used)),
                    LabeledValue::new("Share of filesystem", Quantity::share(self.pool_share())),
                ]
                .into_iter()
                .chain(snapshot_entries),
            ),
        )]
    }
}

fn mount_description(mount: &SubvolumeMount) -> String {
    match mount.access {
        MountAccess::ReadWrite => mount.mount_point.display().to_string(),
        MountAccess::ReadOnly => format!("{} (read-only)", mount.mount_point.display()),
    }
}

pub(crate) fn subvolume_usage_hover_card(usage: &BcachefsSubvolumeUsage) -> Vec<Section> {
    vec![Section::new(
        "Usage",
        dictionary_table(usage.subvolumes.iter().map(|subvolume| {
            LabeledValue::new(
                subvolume.path.display().to_string(),
                Quantity::size(subvolume.used),
            )
        })),
    )]
}

impl StorageSpaceGroup {
    pub(super) fn subvolume_usage_rows(
        filesystem: &MountedFilesystem,
        locale: Locale,
    ) -> Vec<GroupIndicator<'_>> {
        let subvolume_indicators = Self::subvolume_indicators(filesystem, locale);
        match filesystem.subvolume_usage.failure() {
            Some(failure) => subvolume_indicators
                .chain([Self::subvolume_failure_indicator(
                    filesystem,
                    failure.indicator(SUBVOLUME_USAGE_GLYPH.into()),
                )])
                .collect(),
            None => subvolume_indicators.collect(),
        }
    }

    fn subvolume_indicators(
        filesystem: &MountedFilesystem,
        locale: Locale,
    ) -> impl Iterator<Item = GroupIndicator<'_>> {
        let primary_mount_point = filesystem.mount.primary_mount_point();
        filesystem
            .usage
            .get()
            .zip(filesystem.subvolume_usage.get())
            .into_iter()
            .flat_map(move |(usage, subvolume_usage)| {
                subvolume_usage.subvolumes.iter().map(move |subvolume| {
                    SubvolumeUsageIndicator {
                        subvolume,
                        pool_total: usage.total,
                    }
                    .indicator(locale)
                    .with_hover_card(Box::new(move |_| {
                        filesystem.subvolume_usage.hover_card_with(
                            SubvolumeUsageIndicator {
                                subvolume,
                                pool_total: usage.total,
                            }
                            .hover_card(),
                        )
                    }))
                    .refreshed_by(StorageInteraction::Refresh(StorageSource::SubvolumeUsage(
                        primary_mount_point.to_path_buf(),
                    )))
                })
            })
    }

    fn subvolume_failure_indicator<'view>(
        filesystem: &'view MountedFilesystem,
        failure_indicator: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        failure_indicator
            .with_hover_card(Box::new(move |_| {
                filesystem
                    .subvolume_usage
                    .sections_described_by(subvolume_usage_hover_card)
            }))
            .refreshed_by(StorageInteraction::Refresh(StorageSource::SubvolumeUsage(
                filesystem.mount.primary_mount_point().to_path_buf(),
            )))
    }
}

pub struct SubvolumeUsageRow<'model> {
    pub group: MountedFilesystemNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for SubvolumeUsageRow<'model> {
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
