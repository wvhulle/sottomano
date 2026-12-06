use std::borrow::Cow;

use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use self::{inode_usage::INODES_NAME, metadata_room::METADATA_ROOM_NAME};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon},
        panel_node::{Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::storage_menu::storage_space_group::StorageMessage,
};

mod compression_setting;
mod ext4_error_count;
mod ext4_lifetime_writes;
mod inode_usage;
mod metadata_room;
mod mount_access;
mod volume_identity;

use chrono::Locale;
use sottomano_surfaces::hover_cards::hover_card_body::Section;
use sottomano_system_readings::disk_storage::mounted_filesystem_usage::{
    Filesystem, FilesystemUsage,
};

use self::{
    compression_setting::CompressionSettingIndicator, ext4_error_count::Ext4ErrorCountIndicator,
    ext4_lifetime_writes::Ext4LifetimeWritesIndicator, inode_usage::InodeUsageIndicator,
    metadata_room::MetadataRoomIndicator, mount_access::MountAccessIndicator,
    volume_identity::VolumeIdentityIndicator,
};
use super::{MountedFilesystem, StorageInteraction, StorageSource};
use crate::group_indicators::indicator_alert::IndicatorAlert;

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

impl FilesystemPropertyIndicator<'_> {
    fn name(&self) -> &'static str {
        match self {
            FilesystemPropertyIndicator::Mount(_) => "Mount",
            FilesystemPropertyIndicator::Volume(_) => "Volume",
            FilesystemPropertyIndicator::Inodes(_) => INODES_NAME,
            FilesystemPropertyIndicator::MetadataRoom(_) => METADATA_ROOM_NAME,
            FilesystemPropertyIndicator::Compression(_) => "Compression",
            FilesystemPropertyIndicator::Ext4Errors(_) => "Recorded errors",
            FilesystemPropertyIndicator::Ext4Writes(_) => "Writes",
        }
    }

    fn glyph(&self) -> Phosphor {
        match self {
            FilesystemPropertyIndicator::Mount(_) => Phosphor::HardDrive(Weight::Regular),
            FilesystemPropertyIndicator::Volume(_) => Phosphor::IdentificationCard(Weight::Regular),
            FilesystemPropertyIndicator::Inodes(_) => Phosphor::Files(Weight::Regular),
            FilesystemPropertyIndicator::MetadataRoom(_) => {
                Phosphor::TreeStructure(Weight::Regular)
            }
            FilesystemPropertyIndicator::Compression(_) => {
                Phosphor::ArrowsInSimple(Weight::Regular)
            }
            FilesystemPropertyIndicator::Ext4Errors(_) => Phosphor::WarningCircle(Weight::Regular),
            FilesystemPropertyIndicator::Ext4Writes(_) => Phosphor::PencilSimple(Weight::Regular),
        }
    }

    fn readout(&self, locale: Locale) -> IndicatorReadout {
        match self {
            FilesystemPropertyIndicator::Mount(row) => row.readout(),
            FilesystemPropertyIndicator::Volume(row) => row.readout(),
            FilesystemPropertyIndicator::Inodes(row) => row.readout(locale),
            FilesystemPropertyIndicator::MetadataRoom(row) => row.readout(locale),
            FilesystemPropertyIndicator::Compression(row) => row.readout(locale),
            FilesystemPropertyIndicator::Ext4Errors(row) => row.readout(locale),
            FilesystemPropertyIndicator::Ext4Writes(row) => row.readout(locale),
        }
    }

    fn alert(&self, locale: Locale) -> Option<IndicatorAlert> {
        match self {
            FilesystemPropertyIndicator::Inodes(row) => Some(row.alert(locale)),
            FilesystemPropertyIndicator::MetadataRoom(row) => Some(row.alert(locale)),
            FilesystemPropertyIndicator::Ext4Errors(row) => Some(IndicatorAlert::of_severity(
                "Recorded errors",
                row.severity(),
            )),
            FilesystemPropertyIndicator::Mount(_)
            | FilesystemPropertyIndicator::Volume(_)
            | FilesystemPropertyIndicator::Compression(_)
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
        .filter_map(move |property| {
            let row = property.row(usage)?;
            if let FilesystemPropertyIndicator::Ext4Errors(_) = row {
                return None;
            }
            row.alert(locale)
        })
}

pub struct MountedProperty<'model> {
    pub filesystem: &'model MountedFilesystem,
    pub property: FilesystemProperty,
}

impl<'model> PanelNode<'model> for MountedProperty<'model> {
    type Message = StorageMessage;
    type Interaction = StorageInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(
            match self
                .filesystem
                .usage
                .get()
                .and_then(|usage| self.property.row(usage))
            {
                Some(row) => row.name(),
                None => "Filesystem property",
            },
        )
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self
                .filesystem
                .usage
                .get()
                .and_then(|usage| self.property.row(usage))
            {
                Some(row) => row.glyph(),
                None => Phosphor::Info(Weight::Regular),
            }
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        let Some(row) = self
            .filesystem
            .usage
            .get()
            .and_then(|usage| self.property.row(usage))
        else {
            return Vec::new();
        };
        self.filesystem.usage.hover_card_with(row.hover_card())
    }
}

impl<'model> Indicator<'model> for MountedProperty<'model> {
    type Reading = FilesystemUsage;

    fn reading(&self) -> Held<'model, FilesystemUsage> {
        Held::from(&self.filesystem.usage).unlisted_while_absent()
    }

    fn listed(&self, usage: &'model FilesystemUsage) -> Presence {
        match self.property.row(usage) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn readout(
        &self,
        usage: &'model FilesystemUsage,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        match self.property.row(usage) {
            Some(row) => row.readout(config.calendar.locale),
            None => IndicatorReadout::default(),
        }
    }

    fn alert(
        &self,
        usage: &'model FilesystemUsage,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        match self
            .property
            .row(usage)
            .and_then(|row| row.alert(config.calendar.locale))
        {
            Some(alert) => alert,
            None => IndicatorAlert::new(Cow::from(&self.name()), StatusLook::default()),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<StorageMessage, StorageInteraction> {
        Refresh::Interaction(StorageInteraction::Refresh(StorageSource::Usage(
            self.filesystem.mount.primary_mount_point().to_path_buf(),
        )))
    }
}

pub(super) fn mounted_properties(filesystem: &MountedFilesystem) -> Vec<MountedProperty<'_>> {
    LISTED_PROPERTIES
        .into_iter()
        .map(|property| MountedProperty {
            filesystem,
            property,
        })
        .collect()
}
