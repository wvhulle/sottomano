use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
    path::Path,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage, panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::filesystem_indicators::FilesystemIndicatorKey,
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

pub fn mount_group_identity(primary_mount_point: &Path) -> IndicatorGroupKey {
    IndicatorGroupKey::durable(
        IndicatorGroupFamily::StorageSpace,
        primary_mount_point.display().to_string(),
    )
}

pub struct FilesystemCard {
    pub mount: FilesystemMount,
    pub usage: LatestSourceValue<FilesystemUsageSource>,
    pub subvolume_usage: LatestSourceValue<BcachefsSubvolumeUsageSource>,
    pub indicators: ChildNodes<FilesystemCard>,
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
        &self.indicators[key]
    }
}

impl PanelNode for FilesystemCard {
    type ChildKey = FilesystemIndicatorKey;
    type Child = dyn IndicatorNode<FilesystemCard>;
    type ChildMessage = NodeStateMessage;
    type ChildInput<'parent> = FilesystemInput<'parent>;
    type Message = FilesystemMessage;

    fn child_keys(&self) -> impl Iterator<Item = FilesystemIndicatorKey> {
        self.indicators.entries.keys().cloned()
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

pub fn filesystem_indicators(state: &GroupState) -> ChildNodes<FilesystemCard> {
    ChildNodes::default()
        .toasting(
            state,
            FilesystemIndicatorKey::FilesystemSpace,
            AlertWatch::Watched,
            FilesystemSpace::default(),
        )
        .quiet(
            state,
            FilesystemIndicatorKey::MountAccess,
            MountedProperty::from(FilesystemProperty::Mount),
        )
        .quiet(
            state,
            FilesystemIndicatorKey::VolumeIdentity,
            MountedProperty::from(FilesystemProperty::Volume),
        )
        .toasting(
            state,
            FilesystemIndicatorKey::InodeUsage,
            AlertWatch::Watched,
            MountedProperty::from(FilesystemProperty::Inodes),
        )
        .toasting(
            state,
            FilesystemIndicatorKey::MetadataRoom,
            AlertWatch::Watched,
            MountedProperty::from(FilesystemProperty::MetadataRoom),
        )
        .quiet(
            state,
            FilesystemIndicatorKey::CompressionSetting,
            MountedProperty::from(FilesystemProperty::Compression),
        )
        .quiet(
            state,
            FilesystemIndicatorKey::Ext4Errors,
            MountedProperty::from(FilesystemProperty::Ext4Errors),
        )
        .quiet(
            state,
            FilesystemIndicatorKey::Ext4Writes,
            MountedProperty::from(FilesystemProperty::Ext4Writes),
        )
        .quiet(
            state,
            FilesystemIndicatorKey::SubvolumeFailure,
            SubvolumeUsageFailure::default(),
        )
        .quiet(
            state,
            FilesystemIndicatorKey::SnapshotDeletion,
            SnapshotDeletionState::default(),
        )
}

impl FilesystemCard {
    #[must_use]
    pub fn new(mount: FilesystemMount) -> Self {
        let state = GroupState::from(mount_group_identity(mount.primary_mount_point()));
        Self {
            usage: LatestSourceValue::default(),
            subvolume_usage: LatestSourceValue::default(),
            indicators: filesystem_indicators(&state),
            mount,
            state,
        }
    }

    fn input(&self) -> FilesystemInput<'_> {
        FilesystemInput {
            usage: &self.usage,
            subvolume_usage: &self.subvolume_usage,
            group_state: &self.state,
        }
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, FilesystemMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, FilesystemMessage> {
        let input = self.input();
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Archive(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: self.indicators.value(
                    FilesystemIndicatorKey::FilesystemSpace,
                    input,
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        let headline = NodeName::Named(FilesystemIndicatorKey::FilesystemSpace.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    fn reconcile_subvolumes(&mut self) {
        let Some(subvolume_usage) = self.subvolume_usage.get() else {
            return;
        };
        let subvolumes = &subvolume_usage.subvolumes;
        self.indicators.entries.retain(|key, _entry| match key {
            FilesystemIndicatorKey::SubvolumeSpace { path } => {
                subvolumes.iter().any(|subvolume| subvolume.path == *path)
            }
            _ => true,
        });
        subvolumes.iter().for_each(|subvolume| {
            self.indicators.renew_quiet(
                &self.state,
                FilesystemIndicatorKey::SubvolumeSpace {
                    path: subvolume.path.clone(),
                },
                SubvolumeSpace::new(subvolume.path.clone()),
            );
        });
    }

    pub fn update(
        &mut self,
        message: FilesystemMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        match message {
            FilesystemMessage::Usage(delivery) => {
                self.usage.receive(*delivery, clock);
                let input = FilesystemInput {
                    usage: &self.usage,
                    subvolume_usage: &self.subvolume_usage,
                    group_state: &self.state,
                };
                self.indicators
                    .all_readings_changed(input, &self.state, config, clock)
            }
            FilesystemMessage::SubvolumeUsage(delivery) => {
                self.subvolume_usage.receive(*delivery, clock);
                self.reconcile_subvolumes();
                NodeAction::None
            }
            FilesystemMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = FilesystemInput {
                    usage: &self.usage,
                    subvolume_usage: &self.subvolume_usage,
                    group_state: &self.state,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            FilesystemMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    fn usage_liveness(&self) -> Liveness {
        let usage_readers = self.indicators.entries.keys().filter(|key| {
            !matches!(
                key,
                FilesystemIndicatorKey::SubvolumeSpace { .. }
                    | FilesystemIndicatorKey::SubvolumeFailure
            )
        });
        match self.state.liveness() {
            Liveness::Closed => self
                .indicators
                .liveness_among(usage_readers.cloned(), &self.state),
            group_liveness => group_liveness,
        }
    }

    fn subvolume_liveness(&self) -> Liveness {
        let subvolume_readers = self.indicators.entries.keys().filter(|key| {
            matches!(
                key,
                FilesystemIndicatorKey::SubvolumeSpace { .. }
                    | FilesystemIndicatorKey::SubvolumeFailure
            )
        });
        match self.state.liveness() {
            Liveness::Closed => self
                .indicators
                .liveness_among(subvolume_readers.cloned(), &self.state),
            group_liveness => group_liveness,
        }
    }

    pub fn subscription(&self) -> Subscription<FilesystemMessage> {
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
