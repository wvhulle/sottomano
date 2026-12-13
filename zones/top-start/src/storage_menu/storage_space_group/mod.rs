use std::{
    collections::BTreeMap,
    iter::once,
    path::{Path, PathBuf},
    sync::Arc,
};

use corredo::{
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CascadeGroup, DrawPlacement, GroupState, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    NodeValue, PanelNode, RestoredStates,
};
use sottomano_surfaces::{
    background_runtime::{background_work::polled_subscription, clock::Clock},
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        bcachefs_subvolume_usage::BcachefsSubvolumeUsage,
        block_filesystem_mounts::BlockFilesystemDiscovery,
        mounted_filesystem_usage::FilesystemUsage,
    },
};
use sottomano_toml_config::Config;

pub use self::filesystem_properties::FilesystemProperty;
use self::mounted_filesystem_group::{FilesystemCard, FilesystemMessage};
use super::mount_discovery::mount_discovery_section;

mod filesystem_card_lookup;
mod filesystem_properties;
mod filesystem_row_updates;
mod filesystem_usage;
mod mounted_filesystem_group;
mod snapshot_deletion;
mod subvolume_usage;

const BCACHEFS_FS_TYPE: &str = "bcachefs";
const SUBVOLUME_USAGE_GLYPH: Phosphor = Phosphor::FolderSimple(Weight::Regular);

fn instance_action(
    mount_point: &Path,
    action: NodeAction<FilesystemMessage>,
) -> NodeAction<StorageSpaceMessage> {
    let mount_point = mount_point.to_path_buf();
    action.map(move |message| StorageSpaceMessage::Instance(mount_point.clone(), message))
}

fn any_live(livenesses: impl IntoIterator<Item = Liveness>) -> bool {
    livenesses
        .into_iter()
        .any(|liveness| liveness != Liveness::Closed)
}

fn usage_readers_live(card: &FilesystemCard) -> bool {
    any_live(
        [
            card.state.liveness(),
            card.filesystem_space.state.liveness(&card.state),
            card.snapshot_deletion.state.liveness(&card.state),
        ]
        .into_iter()
        .chain(
            card.properties
                .iter()
                .map(|property| property.state.liveness(&card.state)),
        ),
    )
}

fn subvolume_readers_live(card: &FilesystemCard) -> bool {
    any_live(
        [
            card.state.liveness(),
            card.subvolume_failure.state.liveness(&card.state),
        ]
        .into_iter()
        .chain(
            card.subvolumes
                .values()
                .map(|subvolume| subvolume.state.liveness(&card.state)),
        ),
    )
}

pub struct StorageSpaceGroup {
    pub discovery: LatestSourceValue<BlockFilesystemDiscovery>,
    pub cards: BTreeMap<PathBuf, FilesystemCard>,
    pub stored: RestoredStates,
    pub discovery_state: GroupState,
}

#[derive(Debug, Clone)]
pub enum StorageSpaceMessage {
    Discovered(
        Result<Arc<BlockFilesystemDiscovery>, <BlockFilesystemDiscovery as Source>::SourceError>,
    ),
    Instance(PathBuf, FilesystemMessage),
    DiscoveryState(NodeStateMessage),
    Shared(NodeStateMessage),
}

impl StorageSpaceGroup {
    #[must_use]
    pub fn new() -> Self {
        Self {
            discovery: LatestSourceValue::default(),
            cards: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
            discovery_state: GroupState::from(IndicatorGroupIdentity::sole(
                IndicatorGroupFamily::StorageSpace,
            )),
        }
    }

    fn reconcile_cards(
        &mut self,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<StorageSpaceMessage> {
        let Some(discovery) = self.discovery.get() else {
            return NodeAction::None;
        };
        self.cards.retain(|mount_point, card| {
            discovery.filesystems.iter().any(|mount| {
                mount.primary_mount_point() == mount_point.as_path() && *mount == card.mount
            })
        });
        let fresh_cards: Vec<FilesystemCard> = discovery
            .filesystems
            .iter()
            .filter(|mount| !self.cards.contains_key(mount.primary_mount_point()))
            .map(|mount| FilesystemCard::new(mount.clone()))
            .collect();
        let fresh_mount_points: Vec<PathBuf> = fresh_cards
            .iter()
            .map(|card| card.mount.primary_mount_point().to_path_buf())
            .collect();
        self.cards.extend(
            fresh_cards
                .into_iter()
                .map(|card| (card.mount.primary_mount_point().to_path_buf(), card)),
        );
        match &self.stored {
            RestoredStates::Unrestored => NodeAction::None,
            RestoredStates::Restored(stored) => {
                let restore = FilesystemMessage::State(NodeStateMessage::Restore(stored.clone()));
                NodeAction::Batch(
                    fresh_mount_points
                        .iter()
                        .filter_map(|mount_point| {
                            let card = self.cards.get_mut(mount_point)?;
                            Some(instance_action(
                                mount_point,
                                card.update(restore.clone(), config, clock, ()),
                            ))
                        })
                        .collect(),
                )
            }
        }
    }

    #[must_use]
    pub fn cascade_groups<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<CascadeGroup<'node, StorageSpaceMessage>> {
        if self.cards.is_empty() {
            return vec![CascadeGroup {
                identity: self.discovery_state.identity.clone(),
                header: self.view(config, clock, DrawPlacement::MenuHeader(layout), (), ()),
                rows: Vec::new(),
            }];
        }
        self.cards
            .values()
            .map(|card| {
                let instance_key = card.mount.primary_mount_point().to_path_buf();
                CascadeGroup {
                    identity: card.state.identity.clone(),
                    header: card.view(config, clock, DrawPlacement::MenuHeader(layout), (), ()),
                    rows: card.rows_view(config, clock, layout),
                }
                .map(move |message| StorageSpaceMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        identity: &IndicatorGroupIdentity,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> Option<HoverCard> {
        match self
            .cards
            .values()
            .find(|card| card.state.identity == *identity)
        {
            Some(card) => card.card(config, clock, row),
            None if *identity == self.discovery_state.identity => Some(
                NodeGestures::<StorageSpaceMessage>::default()
                    .hover_card([mount_discovery_section(&self.discovery)]),
            ),
            None => None,
        }
    }
}

impl PanelNode for StorageSpaceGroup {
    type Message = StorageSpaceMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, StorageSpaceMessage> {
        let layout = match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => layout,
            DrawPlacement::PanelItem => {
                return Row::with_children(self.cards.values().map(|card| {
                    let instance_key = card.mount.primary_mount_point().to_path_buf();
                    card.view(config, clock, DrawPlacement::PanelItem, (), ())
                        .map(move |message| {
                            StorageSpaceMessage::Instance(instance_key.clone(), message)
                        })
                }))
                .into();
            }
            DrawPlacement::Handle(_) => return Space::new().into(),
        };
        if self.cards.is_empty() {
            return Column::with_children([MenuRow::new(
                MenuRowContent::new(IndicatorGroupFamily::StorageSpace.title())
                    .icon(move |_engagement| {
                        IconGlyph::from(Phosphor::Archive(Weight::Regular))
                            .view(config.theme.font.icon_size_px, text_color)
                    })
                    .value(
                        NodeValue::from(&self.discovery)
                            .view(config, |_discovery| Space::new().into()),
                    )
                    .toggles(self.discovery_state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config))
            .map(StorageSpaceMessage::DiscoveryState)])
            .into();
        }
        Column::with_children(self.cards.iter().map(|(mount_point, card)| {
            let mount_point = mount_point.clone();
            card.view(config, clock, DrawPlacement::MenuHeader(layout), (), ())
                .map(move |message| StorageSpaceMessage::Instance(mount_point.clone(), message))
        }))
        .into()
    }

    fn update(
        &mut self,
        message: StorageSpaceMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<StorageSpaceMessage> {
        match message {
            StorageSpaceMessage::Discovered(delivery) => {
                self.discovery.receive_polled(delivery, clock);
                self.reconcile_cards(config, clock)
            }
            StorageSpaceMessage::Instance(mount_point, message) => {
                match self.cards.get_mut(&mount_point) {
                    Some(card) => {
                        instance_action(&mount_point, card.update(message, config, clock, ()))
                    }
                    None => NodeAction::None,
                }
            }
            StorageSpaceMessage::DiscoveryState(message) => {
                self.discovery_state.update::<StorageSpaceMessage>(message)
            }
            StorageSpaceMessage::Shared(shared) => {
                self.stored.update(&shared);
                let discovery_restored = self
                    .discovery_state
                    .update::<StorageSpaceMessage>(shared.clone());
                let restore = FilesystemMessage::State(shared);
                NodeAction::Batch(
                    once(discovery_restored)
                        .chain(self.cards.iter_mut().map(|(mount_point, card)| {
                            instance_action(
                                mount_point,
                                card.update(restore.clone(), config, clock, ()),
                            )
                        }))
                        .collect(),
                )
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<StorageSpaceMessage> {
        let card_feeds = self.cards.iter().map(|(mount_point, card)| {
            let usage = if usage_readers_live(card) {
                polled_subscription::<FilesystemUsage>(card.mount.clone())
                    .with(mount_point.clone())
                    .map(|(mount_point, delivery)| {
                        StorageSpaceMessage::Instance(
                            mount_point,
                            FilesystemMessage::Usage(Box::new(delivery)),
                        )
                    })
            } else {
                Subscription::none()
            };
            let subvolume_usage =
                if card.mount.fs_type == BCACHEFS_FS_TYPE && subvolume_readers_live(card) {
                    polled_subscription::<BcachefsSubvolumeUsage>(card.mount.clone())
                        .with(mount_point.clone())
                        .map(|(mount_point, delivery)| {
                            StorageSpaceMessage::Instance(
                                mount_point,
                                FilesystemMessage::SubvolumeUsage(Box::new(delivery)),
                            )
                        })
                } else {
                    Subscription::none()
                };
            Subscription::batch([usage, subvolume_usage])
        });
        Subscription::batch(
            once(
                polled_subscription::<BlockFilesystemDiscovery>(())
                    .map(StorageSpaceMessage::Discovered),
            )
            .chain(card_feeds),
        )
    }
}
