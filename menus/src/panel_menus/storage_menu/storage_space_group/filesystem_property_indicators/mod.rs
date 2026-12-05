mod compression_setting_indicator;
mod ext4_error_count_indicator;
mod ext4_lifetime_writes_indicator;
mod inode_usage_indicator;
mod metadata_room_indicator;
mod mount_access_indicator;
mod volume_identity_indicator;

use chrono::Locale;
use sottomano_surfaces::hover_cards::hover_card_body::Section;
use sottomano_system_readings::disk_storage::mounted_filesystem_usage::{
    Filesystem, FilesystemUsage,
};

use self::{
    compression_setting_indicator::CompressionSettingIndicator,
    ext4_error_count_indicator::Ext4ErrorCountIndicator,
    ext4_lifetime_writes_indicator::Ext4LifetimeWritesIndicator,
    inode_usage_indicator::InodeUsageIndicator, metadata_room_indicator::MetadataRoomIndicator,
    mount_access_indicator::MountAccessIndicator,
    volume_identity_indicator::VolumeIdentityIndicator,
};
use super::{MountedFilesystem, StorageInteraction, StorageSource, StorageSpaceGroup};
use crate::group_indicators::{
    group_indicator::GroupIndicator, indicator_alert::IndicatorAlert,
    indicator_group_content::IndicatorListing,
};

const LISTED_PROPERTIES: [FilesystemProperty; 7] = [
    FilesystemProperty::Mount,
    FilesystemProperty::Volume,
    FilesystemProperty::Inodes,
    FilesystemProperty::MetadataRoom,
    FilesystemProperty::Compression,
    FilesystemProperty::Ext4Errors,
    FilesystemProperty::Ext4Writes,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesystemProperty {
    Mount,
    Volume,
    Inodes,
    MetadataRoom,
    Compression,
    Ext4Errors,
    Ext4Writes,
}

impl FilesystemProperty {
    fn listed_for(usage: &FilesystemUsage) -> Vec<FilesystemProperty> {
        LISTED_PROPERTIES
            .into_iter()
            .filter(|property| property.row(usage).is_some())
            .collect()
    }

    fn row<'view>(
        &self,
        usage: &'view FilesystemUsage,
    ) -> Option<FilesystemPropertyIndicator<'view>> {
        match (self, &usage.filesystem) {
            (FilesystemProperty::Mount, _) => {
                Some(FilesystemPropertyIndicator::Mount(MountAccessIndicator {
                    usage,
                }))
            }
            (FilesystemProperty::Volume, _) if !usage.volume.properties.is_empty() => Some(
                FilesystemPropertyIndicator::Volume(VolumeIdentityIndicator { usage }),
            ),
            (
                FilesystemProperty::Inodes,
                Filesystem::Ext4 { inodes, .. } | Filesystem::Xfs { inodes },
            ) if inodes.total > 0 => {
                Some(FilesystemPropertyIndicator::Inodes(InodeUsageIndicator {
                    inodes: *inodes,
                }))
            }
            (FilesystemProperty::MetadataRoom, Filesystem::Btrfs(space)) => Some(
                FilesystemPropertyIndicator::MetadataRoom(MetadataRoomIndicator::Btrfs(space)),
            ),
            (FilesystemProperty::MetadataRoom, Filesystem::Bcachefs(space)) => Some(
                FilesystemPropertyIndicator::MetadataRoom(MetadataRoomIndicator::Bcachefs(space)),
            ),
            (FilesystemProperty::Compression, Filesystem::Btrfs(space)) => {
                enabled_compression(CompressionSettingIndicator::Btrfs(&space.compression))
            }
            (FilesystemProperty::Compression, Filesystem::Bcachefs(space)) => {
                enabled_compression(CompressionSettingIndicator::Bcachefs(space))
            }
            (FilesystemProperty::Ext4Errors, Filesystem::Ext4 { counters, .. }) => Some(
                FilesystemPropertyIndicator::Ext4Errors(Ext4ErrorCountIndicator {
                    recorded_errors: counters.recorded_errors,
                }),
            ),
            (FilesystemProperty::Ext4Writes, Filesystem::Ext4 { counters, .. }) => Some(
                FilesystemPropertyIndicator::Ext4Writes(Ext4LifetimeWritesIndicator {
                    counters: *counters,
                }),
            ),
            _ => None,
        }
    }
}

fn enabled_compression(
    compression_indicator: CompressionSettingIndicator<'_>,
) -> Option<FilesystemPropertyIndicator<'_>> {
    compression_indicator
        .is_enabled()
        .then_some(FilesystemPropertyIndicator::Compression(
            compression_indicator,
        ))
}

enum FilesystemPropertyIndicator<'view> {
    Mount(MountAccessIndicator<'view>),
    Volume(VolumeIdentityIndicator<'view>),
    Inodes(InodeUsageIndicator),
    MetadataRoom(MetadataRoomIndicator<'view>),
    Compression(CompressionSettingIndicator<'view>),
    Ext4Errors(Ext4ErrorCountIndicator),
    Ext4Writes(Ext4LifetimeWritesIndicator),
}

impl<'view> FilesystemPropertyIndicator<'view> {
    fn group_indicator(self, locale: Locale) -> GroupIndicator<'view> {
        match self {
            FilesystemPropertyIndicator::Mount(row) => row.indicator(),
            FilesystemPropertyIndicator::Volume(row) => row.indicator(),
            FilesystemPropertyIndicator::Inodes(row) => row.indicator(locale),
            FilesystemPropertyIndicator::MetadataRoom(row) => row.indicator(locale),
            FilesystemPropertyIndicator::Compression(row) => row.indicator(locale),
            FilesystemPropertyIndicator::Ext4Errors(row) => row.indicator(locale),
            FilesystemPropertyIndicator::Ext4Writes(row) => row.indicator(locale),
        }
    }

    fn alert(&self, locale: Locale) -> Option<IndicatorAlert> {
        match self {
            FilesystemPropertyIndicator::Inodes(row) => Some(row.alert(locale)),
            FilesystemPropertyIndicator::MetadataRoom(row) => Some(row.alert(locale)),
            FilesystemPropertyIndicator::Mount(_)
            | FilesystemPropertyIndicator::Volume(_)
            | FilesystemPropertyIndicator::Compression(_)
            | FilesystemPropertyIndicator::Ext4Errors(_)
            | FilesystemPropertyIndicator::Ext4Writes(_) => None,
        }
    }

    fn hover_card(&self) -> Vec<Section> {
        match self {
            FilesystemPropertyIndicator::Mount(row) => row.hover_card(),
            FilesystemPropertyIndicator::Volume(row) => row.hover_card(),
            FilesystemPropertyIndicator::Inodes(row) => row.hover_card(),
            FilesystemPropertyIndicator::MetadataRoom(row) => row.hover_card(),
            FilesystemPropertyIndicator::Compression(row) => row.hover_card(),
            FilesystemPropertyIndicator::Ext4Errors(row) => row.hover_card(),
            FilesystemPropertyIndicator::Ext4Writes(row) => row.hover_card(),
        }
    }
}

pub(super) fn filesystem_property_alerts(
    usage: &FilesystemUsage,
    locale: Locale,
) -> impl Iterator<Item = IndicatorAlert> {
    FilesystemProperty::listed_for(usage)
        .into_iter()
        .filter_map(move |property| property.row(usage)?.alert(locale))
}

impl StorageSpaceGroup {
    pub(super) fn filesystem_property_listing(
        filesystem: &MountedFilesystem,
        locale: Locale,
    ) -> IndicatorListing<'_> {
        IndicatorListing::Listed(Self::property_indicators(filesystem, locale).collect())
    }

    fn property_indicators(
        filesystem: &MountedFilesystem,
        locale: Locale,
    ) -> impl Iterator<Item = GroupIndicator<'_>> {
        let primary_mount_point = filesystem.mount.primary_mount_point();
        filesystem.usage.get().into_iter().flat_map(move |usage| {
            FilesystemProperty::listed_for(usage)
                .into_iter()
                .filter_map(move |property| {
                    let row = property.row(usage)?;
                    let card_property = property.clone();
                    Some(
                        row.group_indicator(locale)
                            .with_hover_card(Box::new(move |_| {
                                card_property
                                    .row(usage)
                                    .map_or_else(Vec::new, |card_indicator| {
                                        filesystem
                                            .usage
                                            .hover_card_with(card_indicator.hover_card())
                                    })
                            }))
                            .refreshed_by(StorageInteraction::Refresh(StorageSource::Usage(
                                primary_mount_point.to_path_buf(),
                            ))),
                    )
                })
        })
    }
}
