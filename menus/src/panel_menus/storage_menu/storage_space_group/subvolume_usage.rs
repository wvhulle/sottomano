use bytesize::ByteSize;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    SnapshotSource,
    disk_storage::{
        bcachefs_subvolume_usage::{BcachefsSubvolume, BcachefsSubvolumeUsage, SubvolumeMount},
        mounted_filesystem_usage::MountAccess,
    },
};
use sottomano_toml_config::Config;
use uom::si::f64::Ratio;

use super::{MountedFilesystem, SUBVOLUME_USAGE_GLYPH, StorageInteraction, StorageSource};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Absence, Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::storage_menu::storage_space_group::StorageMessage,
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

impl SubvolumeUsageIndicator<'_> {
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

pub struct SubvolumeSpace<'model> {
    pub filesystem: &'model MountedFilesystem,
    pub subvolume: &'model BcachefsSubvolume,
}

impl<'model> PanelNode<'model> for SubvolumeSpace<'model> {
    type Message = StorageMessage;
    type Interaction = StorageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.subvolume.path.display().to_string().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::FolderSimple(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(usage) = self.filesystem.usage.get() else {
            return Vec::new();
        };
        self.filesystem.subvolume_usage.hover_card_with(
            SubvolumeUsageIndicator {
                subvolume: self.subvolume,
                pool_total: usage.total,
            }
            .hover_card(),
        )
    }
}

impl<'model> Indicator<'model> for SubvolumeSpace<'model> {
    type Reading = BcachefsSubvolumeUsage;

    fn reading(&self) -> Held<'model, BcachefsSubvolumeUsage> {
        Held::from(&self.filesystem.subvolume_usage)
    }

    fn readout(
        &self,
        _usage: &'model BcachefsSubvolumeUsage,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                Quantity::size(self.subvolume.used).localized_text(config.calendar.locale),
            ),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<StorageMessage, StorageInteraction> {
        Refresh::Interaction(StorageInteraction::Refresh(StorageSource::SubvolumeUsage(
            self.filesystem.mount.primary_mount_point().to_path_buf(),
        )))
    }
}

pub struct SubvolumeUsageFailure<'model> {
    pub filesystem: &'model MountedFilesystem,
}

impl<'model> PanelNode<'model> for SubvolumeUsageFailure<'model> {
    type Message = StorageMessage;
    type Interaction = StorageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(BcachefsSubvolumeUsage::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SUBVOLUME_USAGE_GLYPH.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.filesystem
            .subvolume_usage
            .sections_described_by(subvolume_usage_hover_card)
    }
}

impl<'model> Indicator<'model> for SubvolumeUsageFailure<'model> {
    type Reading = BcachefsSubvolumeUsage;

    fn reading(&self) -> Held<'model, BcachefsSubvolumeUsage> {
        match self.filesystem.subvolume_usage.failure() {
            Some(failure) => Held::from(failure),
            None => Held::Absent(Absence {
                status_look: StatusLook::default(),
                presence: Presence::Unlisted,
            }),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<StorageMessage, StorageInteraction> {
        Refresh::Interaction(StorageInteraction::Refresh(StorageSource::SubvolumeUsage(
            self.filesystem.mount.primary_mount_point().to_path_buf(),
        )))
    }
}

pub(super) fn subvolume_spaces(filesystem: &MountedFilesystem) -> Vec<SubvolumeSpace<'_>> {
    filesystem
        .subvolume_usage
        .get()
        .into_iter()
        .flat_map(|subvolume_usage| {
            subvolume_usage
                .subvolumes
                .iter()
                .map(|subvolume| SubvolumeSpace {
                    filesystem,
                    subvolume,
                })
        })
        .collect()
}
