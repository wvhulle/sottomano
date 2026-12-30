use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{
        CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
        KeyedChildEvent, ListedIndicator, Liveness, NodeAction, NodeGestures, NodeStateMessage,
        group_state_changed, panel_node::PanelNode, toasting_indicator,
    },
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
    indicator_group_key::NodeName,
    indicator_keys::drive_indicators::DriveIndicatorKey,
    menu_handles::menu_group_keys::StorageGroupKey,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        block_filesystem_mounts::KernelDevice,
        disk_io_activity::{DiskActivity, DiskActivitySource, DiskTransferDirection},
        drive_temperature_health::{DriveHealth, DriveHealthSource},
        whole_disk_space_occupancy::{DiskSpaceOccupancy, DiskSpaceOccupancySource},
    },
};
use sottomano_toml_config::Config;

use super::{
    bcachefs_member::{BcachefsMember, member_devices},
    disk_group_title,
    disk_space::DiskSpace,
    disk_transfer::DiskTransferRate,
    drive_health::DriveHealthState,
    occupancy_source,
};
use crate::storage_menu::{StorageInput, StorageMenu};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskOrdinal {
    OnlyDisk,
    Numbered(usize),
}

pub struct DiskDriveCard {
    pub disk: KernelDevice,
    pub ordinal: DiskOrdinal,
    pub name: NodeName,
    pub occupancy_source: DiskSpaceOccupancySource,
    pub space: LatestSourceValue<DiskSpaceOccupancySource>,
    pub activity: LatestSourceValue<DiskActivitySource>,
    pub indicators: BTreeMap<DriveIndicatorKey, Box<dyn IndicatorNode<DiskDriveCard>>>,
    pub state: GroupState,
}

#[derive(Clone, Copy)]
pub struct DriveInput<'card> {
    pub disk: &'card KernelDevice,
    pub space: &'card LatestSourceValue<DiskSpaceOccupancySource>,
    pub activity: &'card LatestSourceValue<DiskActivitySource>,
    pub group_state: &'card GroupState,
}

#[derive(Debug, Clone)]
pub enum DriveIndicatorMessage {
    Health(Result<DriveHealth, <DriveHealthSource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum DiskDriveMessage {
    Space(Box<Result<DiskSpaceOccupancy, <DiskSpaceOccupancySource as Source>::SourceError>>),
    Activity(Result<DiskActivity, <DiskActivitySource as Source>::SourceError>),
    Indicator(KeyedChildEvent<DriveIndicatorKey, DriveIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<DriveIndicatorKey, DriveIndicatorMessage>> for DiskDriveMessage {
    fn from(event: KeyedChildEvent<DriveIndicatorKey, DriveIndicatorMessage>) -> Self {
        DiskDriveMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for DiskDriveMessage {
    fn from(message: NodeStateMessage) -> Self {
        DiskDriveMessage::State(message)
    }
}

impl Index<DriveIndicatorKey> for DiskDriveCard {
    type Output = dyn IndicatorNode<DiskDriveCard>;

    fn index(&self, key: DriveIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for DiskDriveCard {
    type ChildKey = DriveIndicatorKey;
    type Child = dyn IndicatorNode<DiskDriveCard>;
    type ChildMessage = DriveIndicatorMessage;
    type ChildInput<'parent> = DriveInput<'parent>;
    type Message = DiskDriveMessage;

    fn child_keys(&self) -> impl Iterator<Item = DriveIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for DiskDriveCard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

pub fn drive_indicators() -> BTreeMap<DriveIndicatorKey, Box<dyn IndicatorNode<DiskDriveCard>>> {
    {
        let indicators: [(DriveIndicatorKey, Box<dyn IndicatorNode<DiskDriveCard>>); 4] = [
            (DriveIndicatorKey::DiskSpace, Box::new(DiskSpace::default())),
            (
                DriveIndicatorKey::DriveHealth,
                toasting_indicator(AlertWatch::Watched, DriveHealthState::default()),
            ),
            (
                DriveIndicatorKey::DiskReads,
                Box::new(DiskTransferRate::from(DiskTransferDirection::Read)),
            ),
            (
                DriveIndicatorKey::DiskWrites,
                Box::new(DiskTransferRate::from(DiskTransferDirection::Write)),
            ),
        ];
        BTreeMap::from(indicators)
    }
}

impl DiskDriveCard {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Cylinder(Weight::Regular).into()
    }

    #[must_use]
    pub fn new(
        disk: KernelDevice,
        name: NodeName,
        occupancy_source: DiskSpaceOccupancySource,
    ) -> Self {
        Self {
            disk,
            ordinal: DiskOrdinal::OnlyDisk,
            name,
            occupancy_source,
            space: LatestSourceValue::default(),
            activity: LatestSourceValue::default(),
            indicators: drive_indicators(),
            state: GroupState::default(),
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, DiskDriveMessage> {
        let icon = self
            .node_glyph()
            .view(config.theme.font.icon_size_px, text_color);
        match self.ordinal {
            DiskOrdinal::OnlyDisk => icon,
            DiskOrdinal::Numbered(ordinal) => superscripted(
                config,
                icon,
                ordinal.to_string(),
                StatusLook {
                    activity: Activity::Off,
                    ..StatusLook::default()
                },
            ),
        }
    }

    fn reconcile_members(&mut self, group_key: &StorageGroupKey) {
        let Some(occupancy) = self.space.get() else {
            return;
        };
        self.indicators.retain(|key, _entry| match key {
            DriveIndicatorKey::BcachefsMember { partition } => {
                member_devices(occupancy).any(|device| device.partition == *partition)
            }
            _ => true,
        });
        member_devices(occupancy).for_each(|device| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    DriveIndicatorKey::BcachefsMember {
                        partition: device.partition.clone(),
                    },
                    Box::new(BcachefsMember::new(device.partition.clone())),
                ),
                group_key,
                &self.state,
            );
        });
    }
}

impl GroupNode for DiskDriveCard {
    type Parent = StorageMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![ListedIndicator::discovered(
            BcachefsMember::discovered_glyph(),
            "Each bcachefs member",
            BcachefsMember::listed_sections(),
        )]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: StorageInput<'node>) -> DriveInput<'node> {
        DriveInput {
            disk: &self.disk,
            space: &self.space,
            activity: &self.activity,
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
            icon: self.icon_view(config),
            value: self[DriveIndicatorKey::DiskSpace].headline_value(
                DriveIndicatorKey::DiskSpace,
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
        self[DriveIndicatorKey::DiskSpace].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &StorageGroupKey,
        message: DiskDriveMessage,
        _input: StorageInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DiskDriveMessage> {
        match message {
            DiskDriveMessage::Space(delivery) => {
                self.space.receive(*delivery, clock);
                self.reconcile_members(group_key);
                let input = DriveInput {
                    disk: &self.disk,
                    space: &self.space,
                    activity: &self.activity,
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
            DiskDriveMessage::Activity(delivery) => {
                self.activity.receive(delivery, clock);
                NodeAction::None
            }
            DiskDriveMessage::Indicator(keyed) => {
                let input = DriveInput {
                    disk: &self.disk,
                    space: &self.space,
                    activity: &self.activity,
                    group_state: &self.state,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    keyed,
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            DiskDriveMessage::State(message) => {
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
    ) -> NodeAction<DiskDriveMessage> {
        if let Some(discovery) = input.block_discovery.get() {
            let whole_disks = discovery.whole_disks();
            self.name = disk_group_title(discovery, &self.disk);
            self.occupancy_source = occupancy_source(discovery, &self.disk);
            self.ordinal = match whole_disks.iter().position(|disk| *disk == self.disk) {
                Some(preceding_disks) if whole_disks.len() > 1 => {
                    DiskOrdinal::Numbered(preceding_disks + 1)
                }
                Some(_) | None => DiskOrdinal::OnlyDisk,
            };
        }
        NodeAction::None
    }

    fn subscription(
        &self,
        input: StorageInput<'_>,
        config: &Config,
    ) -> Subscription<DiskDriveMessage> {
        let space_readers = self.indicators.keys().filter(|key| {
            matches!(
                key,
                DriveIndicatorKey::DiskSpace | DriveIndicatorKey::BcachefsMember { .. }
            )
        });
        let space = match self.liveness_among(space_readers.cloned(), &self.state) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(self.occupancy_source.clone())
                .map(|delivery| DiskDriveMessage::Space(Box::new(delivery))),
        };
        let activity = match self.liveness_among(
            [DriveIndicatorKey::DiskReads, DriveIndicatorKey::DiskWrites],
            &self.state,
        ) {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(DiskActivitySource {
                kernel_device: self.disk.clone(),
            })
            .map(DiskDriveMessage::Activity),
        };
        Subscription::batch([
            space,
            activity,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}
