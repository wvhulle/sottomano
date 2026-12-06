use chrono::Locale;
use sottomano_surfaces::indicator_group_identity::IndicatorGroupIdentity;
use sottomano_toml_config::Config;

use self::{
    filesystem_properties::mounted_properties,
    filesystem_usage::FilesystemSpace,
    mounted_filesystem_group::mount_group_identity,
    snapshot_deletion::SnapshotDeletionState,
    subvolume_usage::{SubvolumeUsageFailure, subvolume_spaces},
};
use super::mount_discovery::MountDiscovery;
use crate::group_indicators::{
    indicator_drawing::NodeIcon,
    panel_node::{ErasedGroup, ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
};

mod filesystem_properties;
mod filesystem_usage;
mod mounted_filesystem_group;
mod snapshot_deletion;
mod subvolume_usage;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    disk_storage::{
        bcachefs_subvolume_usage::BcachefsSubvolumeUsage,
        block_filesystem_mounts::{BlockFilesystemDiscovery, FilesystemMount},
        mounted_filesystem_usage::FilesystemUsage,
    },
};

pub use self::filesystem_properties::FilesystemProperty;
use crate::group_indicators::{panel_node::NodeAlerts, subscribed_snapshot::SubscribedSnapshot};

const BCACHEFS_FS_TYPE: &str = "bcachefs";
const SUBVOLUME_USAGE_GLYPH: Phosphor = Phosphor::FolderSimple(Weight::Regular);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageSource {
    MountDiscovery,
    Usage(PathBuf),
    SubvolumeUsage(PathBuf),
}

pub(super) fn mount_group_title(primary_mount_point: &Path) -> NodeName {
    NodeName::Named(format!("Filesystem {}", primary_mount_point.display()).into())
}

pub struct MountedFilesystem {
    mount: FilesystemMount,
    usage: SubscribedSnapshot<FilesystemUsage>,
    subvolume_usage: SubscribedSnapshot<BcachefsSubvolumeUsage>,
}

#[derive(Default)]
pub struct StorageSpaceGroup {
    discovery: SubscribedSnapshot<BlockFilesystemDiscovery>,
    filesystems: BTreeMap<PathBuf, MountedFilesystem>,
}

#[derive(Debug)]
pub enum StorageMessage {
    Discovered(SnapshotDelivery<BlockFilesystemDiscovery>),
    Usage(PathBuf, Box<SnapshotDelivery<FilesystemUsage>>),
    SubvolumeUsage(PathBuf, Box<SnapshotDelivery<BcachefsSubvolumeUsage>>),
}

#[derive(Debug, Clone)]
pub enum StorageInteraction {
    Refresh(StorageSource),
}

impl StorageSpaceGroup {
    pub fn subscription(&self) -> Subscription<StorageMessage> {
        let usages = self.filesystems.iter().map(|(mount_point, filesystem)| {
            snapshot_subscription::<FilesystemUsage>(filesystem.mount.clone())
                .with(mount_point.clone())
                .map(|(mount_point, sample)| StorageMessage::Usage(mount_point, Box::new(sample)))
        });
        let subvolume_usages = self
            .filesystems
            .iter()
            .filter(|(_, filesystem)| filesystem.mount.fs_type == BCACHEFS_FS_TYPE)
            .map(|(mount_point, filesystem)| {
                snapshot_subscription::<BcachefsSubvolumeUsage>(filesystem.mount.clone())
                    .with(mount_point.clone())
                    .map(|(mount_point, sample)| {
                        StorageMessage::SubvolumeUsage(mount_point, Box::new(sample))
                    })
            });
        Subscription::batch(
            [
                snapshot_subscription::<BlockFilesystemDiscovery>(())
                    .map(StorageMessage::Discovered),
            ]
            .into_iter()
            .chain(usages)
            .chain(subvolume_usages),
        )
    }

    fn refresh(&self, source: StorageSource) -> Task<StorageMessage> {
        let discover =
            || first_delivery::<BlockFilesystemDiscovery>(()).map(StorageMessage::Discovered);
        match source {
            StorageSource::MountDiscovery => discover(),
            StorageSource::Usage(primary_mount_point) => {
                let Some(filesystem) = self.filesystems.get(&primary_mount_point) else {
                    return discover();
                };
                first_delivery::<FilesystemUsage>(filesystem.mount.clone()).map(move |sample| {
                    StorageMessage::Usage(primary_mount_point.clone(), Box::new(sample))
                })
            }
            StorageSource::SubvolumeUsage(primary_mount_point) => {
                let Some(filesystem) = self.filesystems.get(&primary_mount_point) else {
                    return discover();
                };
                first_delivery::<BcachefsSubvolumeUsage>(filesystem.mount.clone()).map(
                    move |sample| {
                        StorageMessage::SubvolumeUsage(
                            primary_mount_point.clone(),
                            Box::new(sample),
                        )
                    },
                )
            }
        }
    }

    pub fn update(&mut self, message: StorageMessage, clock: Clock) -> Task<StorageMessage> {
        match message {
            StorageMessage::Discovered(sample) => {
                self.discovery.receive(sample, clock);
                if let Some(discovery) = self.discovery.get() {
                    self.filesystems = discovery
                        .filesystems
                        .iter()
                        .map(|mount| {
                            let mount_point = mount.primary_mount_point().to_path_buf();
                            let filesystem = match self.filesystems.remove(&mount_point) {
                                Some(known) if &known.mount == mount => known,
                                Some(_) | None => MountedFilesystem {
                                    mount: mount.clone(),
                                    usage: SubscribedSnapshot::default(),
                                    subvolume_usage: SubscribedSnapshot::default(),
                                },
                            };
                            (mount_point, filesystem)
                        })
                        .collect();
                }
            }
            StorageMessage::Usage(mount_point, sample) => {
                if let Some(filesystem) = self.filesystems.get_mut(&mount_point) {
                    filesystem.usage.receive(*sample, clock);
                }
            }
            StorageMessage::SubvolumeUsage(mount_point, sample) => {
                if let Some(filesystem) = self.filesystems.get_mut(&mount_point) {
                    filesystem.subvolume_usage.receive(*sample, clock);
                }
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: StorageInteraction) -> Task<StorageMessage> {
        let StorageInteraction::Refresh(source) = interaction;
        self.refresh(source)
    }

    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.filesystems
            .values()
            .map(|filesystem| Self::mount_alerts(filesystem, locale, clock))
            .collect()
    }
}

impl<'model> PanelNode<'model> for &'model MountedFilesystem {
    type Message = StorageMessage;
    type Interaction = StorageInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        mount_group_title(self.mount.primary_mount_point())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Archive(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let filesystem = *self;
        [ErasedIndicator(FilesystemSpace { filesystem }).into()]
            .into_iter()
            .chain(
                mounted_properties(filesystem)
                    .into_iter()
                    .map(|property| ErasedIndicator(property).into()),
            )
            .chain(
                subvolume_spaces(filesystem)
                    .into_iter()
                    .map(|subvolume| ErasedIndicator(subvolume).into()),
            )
            .chain([
                ErasedIndicator(SubvolumeUsageFailure { filesystem }).into(),
                ErasedIndicator(SnapshotDeletionState { filesystem }).into(),
            ])
            .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model MountedFilesystem {
    type Headline = ErasedIndicator<FilesystemSpace<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        mount_group_identity(self.mount.primary_mount_point())
    }

    fn headline(&self) -> ErasedIndicator<FilesystemSpace<'model>> {
        ErasedIndicator(FilesystemSpace { filesystem: self })
    }
}

pub struct StorageDiscovery<'model> {
    pub storage_space: &'model StorageSpaceGroup,
}

impl<'model> StorageDiscovery<'model> {
    fn mount_discovery(&self) -> MountDiscovery<'model> {
        MountDiscovery {
            discovery: &self.storage_space.discovery,
            refresh: StorageInteraction::Refresh(StorageSource::MountDiscovery).into(),
        }
    }
}

impl<'model> PanelNode<'model> for StorageDiscovery<'model> {
    type Message = StorageMessage;
    type Interaction = StorageInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::StorageSpace.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Archive(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        vec![ErasedIndicator(self.mount_discovery()).into()]
    }
}

impl<'model> IndicatorGroup<'model> for StorageDiscovery<'model> {
    type Headline = ErasedIndicator<MountDiscovery<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::StorageSpace)
    }

    fn headline(&self) -> ErasedIndicator<MountDiscovery<'model>> {
        ErasedIndicator(self.mount_discovery())
    }
}

impl StorageSpaceGroup {
    #[must_use]
    pub fn group_nodes(&self) -> Vec<ErasedNode<'_>> {
        if self.filesystems.is_empty() {
            return vec![
                ErasedGroup(StorageDiscovery {
                    storage_space: self,
                })
                .into(),
            ];
        }
        self.filesystems
            .values()
            .map(|filesystem| ErasedGroup(filesystem).into())
            .collect()
    }
}
