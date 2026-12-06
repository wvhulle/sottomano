mod storage_discovery_row;
use chrono::Locale;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::IndicatorGroupIdentity,
};
use sottomano_toml_config::Config;

use self::{
    filesystem_property_row::FilesystemPropertyRow, filesystem_usage_row::FilesystemUsageRow,
    mounted_filesystem_group::mount_group_identity, snapshot_deletion_row::SnapshotDeletionRow,
    storage_discovery_row::StorageDiscoveryRow, subvolume_usage_row::SubvolumeUsageRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{BoxedNode, Liveness, NodeKey, NodePlacement, PanelNode},
    },
    group_menus::group_menu_state::GroupMenuState,
};

mod filesystem_property_row;
mod filesystem_usage_row;
mod mounted_filesystem_group;
mod snapshot_deletion_row;
mod subvolume_usage_row;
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
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupTitle},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    disk_storage::{
        bcachefs_subvolume_usage::BcachefsSubvolumeUsage,
        block_filesystem_mounts::{BlockFilesystemDiscovery, FilesystemMount},
        mounted_filesystem_usage::FilesystemUsage,
    },
};

pub use self::filesystem_property_row::FilesystemProperty;
use super::block_filesystem_discovery_indicator::{
    block_filesystem_discovery_hover_card, block_filesystem_discovery_indicator,
};
use crate::group_indicators::{
    group_indicator::GroupIndicator, panel_node::NodeAlerts,
    subscribed_snapshot::SubscribedSnapshot,
};

const BCACHEFS_FS_TYPE: &str = "bcachefs";
const FILESYSTEM_USAGE_GLYPH: Phosphor = Phosphor::Folders(Weight::Regular);
const SUBVOLUME_USAGE_GLYPH: Phosphor = Phosphor::FolderSimple(Weight::Regular);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageSource {
    MountDiscovery,
    Usage(PathBuf),
    SubvolumeUsage(PathBuf),
}

fn mount_group_title(primary_mount_point: &Path) -> IndicatorGroupTitle {
    IndicatorGroupTitle::Named(format!("Filesystem {}", primary_mount_point.display()).into())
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

    fn discovery_indicator<'view>(
        &'view self,
        discovery_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        discovery_row
            .with_hover_card(Box::new(move |_| {
                self.discovery
                    .sections_described_by(block_filesystem_discovery_hover_card)
            }))
            .refreshed_by(StorageInteraction::Refresh(StorageSource::MountDiscovery))
    }

    #[must_use]
    pub fn handle_alerts(&self, locale: Locale, clock: Clock) -> NodeAlerts {
        self.filesystems
            .values()
            .map(|filesystem| Self::mount_alerts(filesystem, locale, clock))
            .collect()
    }
}

#[derive(Clone, Copy)]
pub struct MountedFilesystemNode<'model> {
    pub filesystem: &'model MountedFilesystem,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> MountedFilesystemNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        mount_group_identity(self.filesystem.mount.primary_mount_point())
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        mount_group_title(self.filesystem.mount.primary_mount_point())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            StorageSpaceGroup::mount_headline(self.filesystem),
        )
    }
}

impl<'model> PanelNode<'model> for MountedFilesystemNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let filesystem = self.filesystem;
        let locale = self.config.calendar.locale;
        StorageSpaceGroup::filesystem_usage_rows(filesystem)
            .into_iter()
            .map(|indicator| Box::new(FilesystemUsageRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                StorageSpaceGroup::filesystem_property_rows(filesystem, locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(FilesystemPropertyRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                StorageSpaceGroup::subvolume_usage_rows(filesystem, locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(SubvolumeUsageRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                StorageSpaceGroup::snapshot_deletion_rows(filesystem)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(SnapshotDeletionRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

#[derive(Clone, Copy)]
pub struct StorageDiscoveryGroupNode<'model> {
    pub storage_space: &'model StorageSpaceGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> StorageDiscoveryGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::StorageSpace)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::StorageSpace.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::StorageSpace,
            self.storage_space
                .discovery_indicator(self.storage_space.discovery.indicator(
                    |held_snapshot| block_filesystem_discovery_indicator(held_snapshot),
                    FILESYSTEM_USAGE_GLYPH.into(),
                ))
                .with_headline_glyph(Phosphor::Archive(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for StorageDiscoveryGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let storage_space = self.storage_space;
        storage_space
            .discovery
            .indicator_rows(
                |held_snapshot| vec![block_filesystem_discovery_indicator(held_snapshot)],
                FILESYSTEM_USAGE_GLYPH.into(),
            )
            .into_iter()
            .map(|discovery_row| storage_space.discovery_indicator(discovery_row))
            .into_iter()
            .map(|indicator| {
                Box::new(StorageDiscoveryRow { group, indicator }) as BoxedNode<'model>
            })
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}

impl StorageSpaceGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        if self.filesystems.is_empty() {
            return vec![Box::new(StorageDiscoveryGroupNode {
                storage_space: self,
                config,
                node_states,
            })];
        }
        self.filesystems
            .values()
            .map(|filesystem| {
                Box::new(MountedFilesystemNode {
                    filesystem,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .collect()
    }
}
