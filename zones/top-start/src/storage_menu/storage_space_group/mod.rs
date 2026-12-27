use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
    path::{Path, PathBuf},
};

use corredo::{
    popovers::{MenuRow, MenuRowContent, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, CascadeGroup, DrawPlacement, GroupState, NodeAction, NodeGestures, NodeStateMessage,
    NodeValue, RestoredStates, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    menu_handles::node_key::NodeKey,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::disk_storage::block_filesystem_mounts::BlockFilesystemDiscoverySource;
use sottomano_toml_config::Config;

use self::mounted_filesystem_group::{FilesystemCard, FilesystemMessage};
use super::mount_discovery::mount_discovery_section;

mod filesystem_properties;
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

pub struct StorageSpaceGroup {
    pub cards: BTreeMap<PathBuf, FilesystemCard>,
    pub stored: RestoredStates,
    pub discovery_state: GroupState,
}

#[derive(Debug, Clone)]
pub enum StorageSpaceMessage {
    DiscoveryRenewed,
    Instance(PathBuf, FilesystemMessage),
    DiscoveryState(NodeStateMessage),
    Shared(NodeStateMessage),
}

impl Default for StorageSpaceGroup {
    fn default() -> Self {
        Self {
            cards: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
            discovery_state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::StorageSpace,
            )),
        }
    }
}

impl StorageSpaceGroup {
    fn reconcile_cards(
        &mut self,
        discovery: &LatestSourceValue<BlockFilesystemDiscoverySource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<StorageSpaceMessage> {
        let Some(discovery) = discovery.get() else {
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
                                card.update(restore.clone(), config, clock),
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
        discovery: &'node LatestSourceValue<BlockFilesystemDiscoverySource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, StorageSpaceMessage>> {
        if self.cards.is_empty() {
            return vec![CascadeGroup {
                key: self.discovery_state.key.clone(),
                group_row: self.view(config, clock, DrawPlacement::GroupRow(layout), discovery),
                rows: Vec::new(),
            }];
        }
        self.cards
            .values()
            .map(|card| {
                let instance_key = card.mount.primary_mount_point().to_path_buf();
                CascadeGroup::with_rows_when_open(
                    card.state.key.clone(),
                    card.view(config, clock, DrawPlacement::GroupRow(layout)),
                    open_submenus,
                    || card.rows_view(config, clock, layout),
                )
                .map(move |message| StorageSpaceMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
        discovery: &LatestSourceValue<BlockFilesystemDiscoverySource>,
        group_key: &IndicatorGroupKey,
        row: &NodeName,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        match self
            .cards
            .values()
            .find(|card| card.state.key == *group_key)
        {
            Some(card) => card.card(row, config, clock),
            None if *group_key == self.discovery_state.key => CardOffer::Card(
                NodeGestures::<StorageSpaceMessage>::default()
                    .hover_card([mount_discovery_section(discovery)]),
            ),
            None => CardOffer::NoCard,
        }
    }
}

impl Index<PathBuf> for StorageSpaceGroup {
    type Output = FilesystemCard;

    fn index(&self, mount_point: PathBuf) -> &Self::Output {
        &self.cards[&mount_point]
    }
}

impl Display for StorageSpaceGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::StorageSpace.title())
    }
}

impl PanelNode for StorageSpaceGroup {
    type ChildKey = PathBuf;
    type Child = FilesystemCard;
    type ChildMessage = FilesystemMessage;
    type ChildInput<'parent> = ();
    type Message = StorageSpaceMessage;

    fn child_keys(&self) -> impl Iterator<Item = PathBuf> {
        self.cards.keys().cloned()
    }
}

impl StorageSpaceGroup {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        discovery: &'node LatestSourceValue<BlockFilesystemDiscoverySource>,
    ) -> Element<'node, StorageSpaceMessage> {
        let layout = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => layout,
            DrawPlacement::PanelItem => {
                return Row::with_children(self.cards.values().map(|card| {
                    let instance_key = card.mount.primary_mount_point().to_path_buf();
                    card.view(config, clock, DrawPlacement::PanelItem)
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
                MenuRowContent::new(self.to_string())
                    .icon(move |_engagement| {
                        IconGlyph::from(Phosphor::Archive(Weight::Regular))
                            .view(config.theme.font.icon_size_px, text_color)
                    })
                    .value(
                        NodeValue::from(discovery).view(config, |_discovery| Space::new().into()),
                    )
                    .toggles(self.discovery_state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config))
            .map(StorageSpaceMessage::DiscoveryState)])
            .into();
        }
        Column::with_children(self.cards.iter().map(|(mount_point, card)| {
            let mount_point = mount_point.clone();
            card.view(config, clock, DrawPlacement::GroupRow(layout))
                .map(move |message| StorageSpaceMessage::Instance(mount_point.clone(), message))
        }))
        .into()
    }

    pub fn update(
        &mut self,
        message: StorageSpaceMessage,
        config: &Config,
        clock: Clock,
        discovery: &LatestSourceValue<BlockFilesystemDiscoverySource>,
    ) -> NodeAction<StorageSpaceMessage> {
        match message {
            StorageSpaceMessage::DiscoveryRenewed => self.reconcile_cards(discovery, config, clock),
            StorageSpaceMessage::Instance(mount_point, message) => {
                match self.cards.get_mut(&mount_point) {
                    Some(card) => {
                        instance_action(&mount_point, card.update(message, config, clock))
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
                                card.update(restore.clone(), config, clock),
                            )
                        }))
                        .collect(),
                )
            }
        }
    }

    pub fn subscription(&self) -> Subscription<StorageSpaceMessage> {
        Subscription::batch(self.cards.iter().map(|(mount_point, card)| {
            card.subscription()
                .with(mount_point.clone())
                .map(|(mount_point, message)| StorageSpaceMessage::Instance(mount_point, message))
        }))
    }
}
