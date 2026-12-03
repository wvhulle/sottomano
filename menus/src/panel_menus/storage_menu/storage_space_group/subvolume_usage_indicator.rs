use bytesize::ByteSize;
use chrono::Locale;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::disk_storage::{
    bcachefs_subvolume_usage::{BcachefsSubvolume, BcachefsSubvolumeUsage, SubvolumeMount},
    mounted_filesystem_usage::MountAccess,
};
use sottomano_toml_config::severity::Severity;
use uom::si::f64::Ratio;

use super::{
    MountedFilesystem, SUBVOLUME_USAGE_GLYPH, StorageInteraction, StorageSource, StorageSpaceGroup,
};
use crate::group_indicators::{
    gauge::percent_fill,
    group_indicator::GroupIndicator,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
    indicator_group_content::IndicatorListing,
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
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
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
    pub(super) fn subvolume_usage_listing(
        filesystem: &MountedFilesystem,
        locale: Locale,
    ) -> IndicatorListing<'_> {
        let subvolume_indicators = Self::subvolume_indicators(filesystem, locale).collect();
        match filesystem.subvolume_usage.failure() {
            Some(failure) => IndicatorListing::Incomplete {
                listed_indicators: subvolume_indicators,
                unread_sources: vec![Self::subvolume_failure_indicator(
                    filesystem,
                    failure.indicator(SUBVOLUME_USAGE_GLYPH.into()),
                )],
            },
            None => IndicatorListing::Listed(subvolume_indicators),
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use uom::si::ratio::percent;

    use super::*;

    #[test]
    fn indicator_has_no_gauge_that_would_replace_its_label() {
        let subvolume = BcachefsSubvolume {
            path: PathBuf::from("/home"),
            used: ByteSize::gib(1),
            only_in_snapshots: ByteSize::b(0),
            snapshot_count: 0,
            mounts: Vec::new(),
        };
        let row = SubvolumeUsageIndicator {
            subvolume: &subvolume,
            pool_total: ByteSize::gib(4),
        };
        assert_eq!(
            row.indicator(Locale::en_US)
                .shown_readout()
                .expect("a readout indicator")
                .gauge,
            ReadoutGauge::Ungauged
        );
    }

    fn row_share(used: ByteSize, pool_total: ByteSize) -> i64 {
        let subvolume = BcachefsSubvolume {
            path: PathBuf::from("/home"),
            used,
            only_in_snapshots: ByteSize::b(0),
            snapshot_count: 0,
            mounts: Vec::new(),
        };
        SubvolumeUsageIndicator {
            subvolume: &subvolume,
            pool_total,
        }
        .pool_share()
        .get::<percent>()
        .round() as i64
    }

    #[test]
    fn share_is_of_the_whole_filesystem() {
        assert_eq!(row_share(ByteSize::gib(1), ByteSize::gib(4)), 25);
    }

    #[test]
    fn share_stays_within_bounds() {
        assert_eq!(row_share(ByteSize::gib(8), ByteSize::gib(4)), 100);
        assert_eq!(row_share(ByteSize::gib(1), ByteSize::b(0)), 0);
    }

    #[test]
    fn read_only_mounts_are_marked() {
        let read_only = SubvolumeMount {
            mount_point: PathBuf::from("/nix/store"),
            access: MountAccess::ReadOnly,
        };
        assert_eq!(mount_description(&read_only), "/nix/store (read-only)");
    }
}
