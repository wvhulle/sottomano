use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    iter::once,
    ops::Index,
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
    CardOffer, CascadeGroup, DrawPlacement, GroupState, NodeAction, NodeStateMessage, NodeValue,
    RestoredStates, panel_node::PanelNode,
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
    notification_toasts::membership_changes::MemberBaseline,
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::disk_storage::{
    block_filesystem_mounts::{
        BlockFilesystemDiscovery, BlockFilesystemDiscoverySource, KernelDevice,
    },
    whole_disk_space_occupancy::DiskSpaceOccupancySource,
};
use sottomano_toml_config::Config;

use self::disk_drive_card::{DiskDriveCard, DiskDriveMessage, DiskOrdinal};

mod bcachefs_member;
mod disk_drive_card;
mod disk_space;
mod disk_transfer;
mod drive_health;
mod drive_notices;

const HARD_DRIVES_GLYPH: Phosphor = Phosphor::HardDrives(Weight::Regular);

fn disk_group_identity(disk: &KernelDevice) -> IndicatorGroupKey {
    IndicatorGroupKey::durable(IndicatorGroupFamily::PhysicalDrive, disk.name.clone())
}

fn disk_group_title(discovery: &BlockFilesystemDiscovery, disk: &KernelDevice) -> NodeName {
    match discovery.drive_models.get(disk) {
        Some(model) => NodeName::Named(model.clone().into()),
        None => NodeName::Named(
            format!(
                "{} {}",
                IndicatorGroupFamily::PhysicalDrive.title(),
                disk.name
            )
            .into(),
        ),
    }
}

fn occupancy_source(
    discovery: &BlockFilesystemDiscovery,
    disk: &KernelDevice,
) -> DiskSpaceOccupancySource {
    DiskSpaceOccupancySource {
        disk: disk.clone(),
        filesystems: discovery.filesystems.clone(),
    }
}

fn instance_action(
    disk: &KernelDevice,
    action: NodeAction<DiskDriveMessage>,
) -> NodeAction<PhysicalDriveMessage> {
    let disk = disk.clone();
    action.map(move |message| PhysicalDriveMessage::Instance(disk.clone(), message))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryHistory {
    FirstDelivery,
    LaterDelivery,
}

pub struct PhysicalDriveGroup {
    pub cards: BTreeMap<KernelDevice, DiskDriveCard>,
    pub stored: RestoredStates,
    pub discovery_state: GroupState,
}

#[derive(Debug, Clone)]
pub enum PhysicalDriveMessage {
    DiscoveryRenewed(DiscoveryHistory),
    Instance(KernelDevice, DiskDriveMessage),
    DiscoveryState(NodeStateMessage),
    Shared(NodeStateMessage),
}

impl Default for PhysicalDriveGroup {
    fn default() -> Self {
        Self {
            cards: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
            discovery_state: GroupState::from(IndicatorGroupKey::sole(
                IndicatorGroupFamily::PhysicalDrive,
            )),
        }
    }
}

impl PhysicalDriveGroup {
    fn receive_discovery(
        &mut self,
        discovery: &LatestSourceValue<BlockFilesystemDiscoverySource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PhysicalDriveMessage> {
        let Some(discovery) = discovery.get() else {
            return NodeAction::None;
        };
        let whole_disks = discovery.whole_disks();
        self.cards.retain(|disk, _card| whole_disks.contains(disk));
        self.cards.values_mut().for_each(|card| {
            card.name = disk_group_title(discovery, &card.disk);
            card.occupancy_source = occupancy_source(discovery, &card.disk);
        });
        let fresh_disks: Vec<KernelDevice> = whole_disks
            .iter()
            .filter(|disk| !self.cards.contains_key(*disk))
            .cloned()
            .collect();
        self.cards.extend(fresh_disks.iter().map(|disk| {
            let card = DiskDriveCard::new(
                disk.clone(),
                disk_group_identity(disk),
                disk_group_title(discovery, disk),
                occupancy_source(discovery, disk),
            );
            (disk.clone(), card)
        }));
        let numbered = self.cards.len() > 1;
        self.cards
            .values_mut()
            .zip(1..)
            .for_each(|(card, ordinal)| {
                card.ordinal = if numbered {
                    DiskOrdinal::Numbered(ordinal)
                } else {
                    DiskOrdinal::OnlyDisk
                };
            });
        match &self.stored {
            RestoredStates::Unrestored => NodeAction::None,
            RestoredStates::Restored(stored) => {
                let restore = DiskDriveMessage::State(NodeStateMessage::Restore(stored.clone()));
                NodeAction::Batch(
                    fresh_disks
                        .iter()
                        .filter_map(|disk| {
                            let card = self.cards.get_mut(disk)?;
                            Some(instance_action(
                                disk,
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
    ) -> Vec<CascadeGroup<'node, PhysicalDriveMessage>> {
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
                let instance_key = card.disk.clone();
                CascadeGroup::with_rows_when_open(
                    card.state.key.clone(),
                    card.view(config, clock, DrawPlacement::GroupRow(layout)),
                    open_submenus,
                    || card.rows_view(config, clock, layout),
                )
                .map(move |message| PhysicalDriveMessage::Instance(instance_key.clone(), message))
            })
            .collect()
    }

    #[must_use]
    pub fn card(
        &self,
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
            None => CardOffer::NoCard,
        }
    }
}

impl Index<KernelDevice> for PhysicalDriveGroup {
    type Output = DiskDriveCard;

    fn index(&self, disk: KernelDevice) -> &Self::Output {
        &self.cards[&disk]
    }
}

impl Display for PhysicalDriveGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::PhysicalDrive.title())
    }
}

impl PanelNode for PhysicalDriveGroup {
    type ChildKey = KernelDevice;
    type Child = DiskDriveCard;
    type ChildMessage = DiskDriveMessage;
    type ChildInput<'parent> = ();
    type Message = PhysicalDriveMessage;

    fn child_keys(&self) -> impl Iterator<Item = KernelDevice> {
        self.cards.keys().cloned()
    }
}

impl PhysicalDriveGroup {
    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        discovery: &'node LatestSourceValue<BlockFilesystemDiscoverySource>,
    ) -> Element<'node, PhysicalDriveMessage> {
        let layout = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => layout,
            DrawPlacement::PanelItem => {
                return Row::with_children(self.cards.values().map(|card| {
                    let instance_key = card.disk.clone();
                    card.view(config, clock, DrawPlacement::PanelItem)
                        .map(move |message| {
                            PhysicalDriveMessage::Instance(instance_key.clone(), message)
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
                        IconGlyph::from(Phosphor::Cylinder(Weight::Regular))
                            .view(config.theme.font.icon_size_px, text_color)
                    })
                    .value(
                        NodeValue::from(discovery).view(config, |_discovery| Space::new().into()),
                    )
                    .toggles(self.discovery_state.toggles(config, [])),
            )
            .view(layout, menu_metrics(config))
            .map(PhysicalDriveMessage::DiscoveryState)])
            .into();
        }
        Column::with_children(self.cards.values().map(|card| {
            let disk = card.disk.clone();
            card.view(config, clock, DrawPlacement::GroupRow(layout))
                .map(move |message| PhysicalDriveMessage::Instance(disk.clone(), message))
        }))
        .into()
    }

    pub fn update(
        &mut self,
        message: PhysicalDriveMessage,
        config: &Config,
        clock: Clock,
        discovery: &LatestSourceValue<BlockFilesystemDiscoverySource>,
    ) -> NodeAction<PhysicalDriveMessage> {
        match message {
            PhysicalDriveMessage::DiscoveryRenewed(history) => {
                let baseline = match history {
                    DiscoveryHistory::LaterDelivery => {
                        MemberBaseline::Delivered(self.cards.keys().cloned().collect())
                    }
                    DiscoveryHistory::FirstDelivery => MemberBaseline::Awaiting,
                };
                let reconciled = self.receive_discovery(discovery, config, clock);
                let notices = self.membership_notices(discovery, &baseline, config);
                NodeAction::Batch(
                    once(reconciled)
                        .chain(notices.into_iter().map(NodeAction::Notify))
                        .collect(),
                )
            }
            PhysicalDriveMessage::Instance(disk, message) => match self.cards.get_mut(&disk) {
                Some(card) => instance_action(&disk, card.update(message, config, clock)),
                None => NodeAction::None,
            },
            PhysicalDriveMessage::DiscoveryState(message) => {
                self.discovery_state.update::<PhysicalDriveMessage>(message)
            }
            PhysicalDriveMessage::Shared(shared) => {
                self.stored.update(&shared);
                let discovery_restored = self
                    .discovery_state
                    .update::<PhysicalDriveMessage>(shared.clone());
                let restore = DiskDriveMessage::State(shared);
                NodeAction::Batch(
                    once(discovery_restored)
                        .chain(self.cards.values_mut().map(|card| {
                            let disk = card.disk.clone();
                            instance_action(&disk, card.update(restore.clone(), config, clock))
                        }))
                        .collect(),
                )
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<PhysicalDriveMessage> {
        Subscription::batch(self.cards.iter().map(|(disk, card)| {
            card.subscription(config)
                .with(disk.clone())
                .map(|(disk, message)| PhysicalDriveMessage::Instance(disk, message))
        }))
    }
}
