use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode, KeyedChildEvent,
    ListedIndicator, Liveness, NodeAction, NodeGestures, NodeStateMessage, group_state_changed,
    panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::{background_work::source_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_keys::filesystem_indicators::FilesystemIndicatorKey,
    menu_handles::menu_group_keys::StorageGroupKey,
};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        bcachefs_subvolume_usage::{BcachefsSubvolumeUsage, BcachefsSubvolumeUsageSource},
        block_filesystem_mounts::FilesystemMount,
        mounted_filesystem_usage::{FilesystemUsage, FilesystemUsageSource},
    },
};
use sottomano_toml_config::Config;

use super::{
    BCACHEFS_FS_TYPE,
    filesystem_properties::{FilesystemProperty, MountedProperty},
    filesystem_usage::FilesystemSpace,
    snapshot_deletion::SnapshotDeletionState,
    subvolume_usage::{SubvolumeSpace, SubvolumeUsageFailure},
};
use crate::storage_menu::{StorageInput, StorageMenu};

pub struct FilesystemCard {
    pub mount: FilesystemMount,
    pub usage: LatestSourceValue<FilesystemUsageSource>,
    pub subvolume_usage: LatestSourceValue<BcachefsSubvolumeUsageSource>,
    pub indicators: BTreeMap<FilesystemIndicatorKey, Box<dyn IndicatorNode<FilesystemCard>>>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct FilesystemInput<'card> {
    pub usage: &'card LatestSourceValue<FilesystemUsageSource>,
    pub subvolume_usage: &'card LatestSourceValue<BcachefsSubvolumeUsageSource>,
    pub group_state: &'card GroupState,
}

#[derive(Debug, Clone)]
pub enum FilesystemMessage {
    Usage(Box<Result<FilesystemUsage, <FilesystemUsageSource as Source>::SourceError>>),
    SubvolumeUsage(
        Box<Result<BcachefsSubvolumeUsage, <BcachefsSubvolumeUsageSource as Source>::SourceError>>,
    ),
    Indicator(KeyedChildEvent<FilesystemIndicatorKey, NodeStateMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<FilesystemIndicatorKey, NodeStateMessage>> for FilesystemMessage {
    fn from(event: KeyedChildEvent<FilesystemIndicatorKey, NodeStateMessage>) -> Self {
        FilesystemMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for FilesystemMessage {
    fn from(message: NodeStateMessage) -> Self {
        FilesystemMessage::State(message)
    }
}

impl Index<FilesystemIndicatorKey> for FilesystemCard {
    type Output = dyn IndicatorNode<FilesystemCard>;

    fn index(&self, key: FilesystemIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for FilesystemCard {
    type ChildKey = FilesystemIndicatorKey;
    type Child = dyn IndicatorNode<FilesystemCard>;
    type ChildMessage = NodeStateMessage;
    type ChildInput<'parent> = FilesystemInput<'parent>;
    type Message = FilesystemMessage;

    fn child_keys(&self) -> impl Iterator<Item = FilesystemIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for FilesystemCard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Filesystem {}",
            self.mount.primary_mount_point().display()
        )
    }
}

pub fn filesystem_indicators()
-> BTreeMap<FilesystemIndicatorKey, Box<dyn IndicatorNode<FilesystemCard>>> {
    {
        let indicators: [(
            FilesystemIndicatorKey,
            Box<dyn IndicatorNode<FilesystemCard>>,
        ); 10] = [
            (
                FilesystemIndicatorKey::FilesystemSpace,
                toasting_indicator(AlertWatch::Watched, FilesystemSpace::default()),
            ),
            (
                FilesystemIndicatorKey::MountAccess,
                Box::new(MountedProperty::from(FilesystemProperty::Mount)),
            ),
            (
                FilesystemIndicatorKey::VolumeIdentity,
                Box::new(MountedProperty::from(FilesystemProperty::Volume)),
            ),
            (
                FilesystemIndicatorKey::InodeUsage,
                toasting_indicator(
                    AlertWatch::Watched,
                    MountedProperty::from(FilesystemProperty::Inodes),
                ),
            ),
            (
                FilesystemIndicatorKey::MetadataRoom,
                toasting_indicator(
                    AlertWatch::Watched,
                    MountedProperty::from(FilesystemProperty::MetadataRoom),
                ),
            ),
            (
                FilesystemIndicatorKey::CompressionSetting,
                Box::new(MountedProperty::from(FilesystemProperty::Compression)),
            ),
            (
                FilesystemIndicatorKey::Ext4Errors,
                Box::new(MountedProperty::from(FilesystemProperty::Ext4Errors)),
            ),
            (
                FilesystemIndicatorKey::Ext4Writes,
                Box::new(MountedProperty::from(FilesystemProperty::Ext4Writes)),
            ),
            (
                FilesystemIndicatorKey::SubvolumeFailure,
                Box::new(SubvolumeUsageFailure::default()),
            ),
            (
                FilesystemIndicatorKey::SnapshotDeletion,
                Box::new(SnapshotDeletionState::default()),
            ),
        ];
        BTreeMap::from(indicators)
    }
}

impl FilesystemCard {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Archive(Weight::Regular).into()
    }

    #[must_use]
    pub fn new(mount: FilesystemMount) -> Self {
        Self {
            usage: LatestSourceValue::default(),
            subvolume_usage: LatestSourceValue::default(),
            indicators: filesystem_indicators(),
            state: GroupState::default(),
            mount,
        }
    }

    fn reconcile_subvolumes(&mut self, group_key: &StorageGroupKey) {
        let Some(subvolume_usage) = self.subvolume_usage.get() else {
            return;
        };
        let subvolumes = &subvolume_usage.subvolumes;
        self.indicators.retain(|key, _entry| match key {
            FilesystemIndicatorKey::SubvolumeSpace { path } => {
                subvolumes.iter().any(|subvolume| subvolume.path == *path)
            }
            _ => true,
        });
        subvolumes.iter().for_each(|subvolume| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    FilesystemIndicatorKey::SubvolumeSpace {
                        path: subvolume.path.clone(),
                    },
                    Box::new(SubvolumeSpace::new(subvolume.path.clone())),
                ),
                group_key,
                &self.state,
            );
        });
    }

    fn usage_liveness(&self) -> Liveness {
        let usage_readers = self.indicators.keys().filter(|key| {
            !matches!(
                key,
                FilesystemIndicatorKey::SubvolumeSpace { .. }
                    | FilesystemIndicatorKey::SubvolumeFailure
            )
        });
        match self.state.liveness() {
            Liveness::Closed => self.liveness_among(usage_readers.cloned(), &self.state),
            group_liveness => group_liveness,
        }
    }

    fn subvolume_liveness(&self) -> Liveness {
        let subvolume_readers = self.indicators.keys().filter(|key| {
            matches!(
                key,
                FilesystemIndicatorKey::SubvolumeSpace { .. }
                    | FilesystemIndicatorKey::SubvolumeFailure
            )
        });
        match self.state.liveness() {
            Liveness::Closed => self.liveness_among(subvolume_readers.cloned(), &self.state),
            group_liveness => group_liveness,
        }
    }
}

impl GroupNode for FilesystemCard {
    type Parent = StorageMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![ListedIndicator::discovered(
            SubvolumeSpace::discovered_glyph(),
            "Each subvolume",
            SubvolumeSpace::listed_sections(),
        )]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: StorageInput<'node>) -> FilesystemInput<'node> {
        FilesystemInput {
            usage: &self.usage,
            subvolume_usage: &self.subvolume_usage,
            group_state: &self.state,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: StorageInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: self[FilesystemIndicatorKey::FilesystemSpace].headline_value(
                FilesystemIndicatorKey::FilesystemSpace,
                self.child_input(input),
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: StorageInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[FilesystemIndicatorKey::FilesystemSpace].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        group_key: &StorageGroupKey,
        message: FilesystemMessage,
        _input: StorageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        let input = FilesystemInput {
            usage: &self.usage,
            subvolume_usage: &self.subvolume_usage,
            group_state: &self.state,
        };
        match message {
            FilesystemMessage::Usage(delivery) => {
                self.usage.receive(*delivery, clock);
                let input = FilesystemInput {
                    usage: &self.usage,
                    subvolume_usage: &self.subvolume_usage,
                    group_state: &self.state,
                };
                Self::readings_changed(
                    &mut self.indicators,
                    |_key| true,
                    input,
                    group_key,
                    config,
                    clock,
                )
            }
            FilesystemMessage::SubvolumeUsage(delivery) => {
                self.subvolume_usage.receive(*delivery, clock);
                self.reconcile_subvolumes(group_key);
                NodeAction::None
            }
            FilesystemMessage::Indicator(keyed) => Self::update_indicator(
                &mut self.indicators,
                keyed,
                input,
                group_key,
                &self.state,
                config,
                clock,
            ),
            FilesystemMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn parent_reading_changed(
        &mut self,
        _group_key: &StorageGroupKey,
        input: StorageInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        if let Some(discovery) = input.block_discovery.get()
            && let Some(mount) = discovery
                .filesystems
                .iter()
                .find(|mount| mount.primary_mount_point() == self.mount.primary_mount_point())
        {
            self.mount = mount.clone();
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: StorageInput<'_>,
        _config: &Config,
    ) -> Subscription<FilesystemMessage> {
        let usage = match self.usage_liveness() {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(FilesystemUsageSource {
                filesystem_mount: self.mount.clone(),
            })
            .map(|delivery| FilesystemMessage::Usage(Box::new(delivery))),
        };
        let subvolume_usage = match self.subvolume_liveness() {
            Liveness::Open | Liveness::Shown if self.mount.fs_type == BCACHEFS_FS_TYPE => {
                source_subscription(BcachefsSubvolumeUsageSource {
                    filesystem_mount: self.mount.clone(),
                })
                .map(|delivery| FilesystemMessage::SubvolumeUsage(Box::new(delivery)))
            }
            Liveness::Open | Liveness::Shown | Liveness::Closed => Subscription::none(),
        };
        Subscription::batch([usage, subvolume_usage])
    }
}
