use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{
        CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
        KeyedChildEvent, Liveness, NodeAction, NodeGestures, NodeStateMessage,
        panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupKey, NodeName},
    indicator_keys::drive_indicators::DriveIndicatorKey,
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
    disk_space::DiskSpace,
    disk_transfer::DiskTransferRate,
    drive_health::DriveHealthState,
};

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
    pub indicators: ChildNodes<DiskDriveCard>,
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
        &self.indicators[key]
    }
}

impl PanelNode for DiskDriveCard {
    type ChildKey = DriveIndicatorKey;
    type Child = dyn IndicatorNode<DiskDriveCard>;
    type ChildMessage = DriveIndicatorMessage;
    type ChildInput<'parent> = DriveInput<'parent>;
    type Message = DiskDriveMessage;

    fn child_keys(&self) -> impl Iterator<Item = DriveIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for DiskDriveCard {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

pub fn drive_indicators(state: &GroupState) -> ChildNodes<DiskDriveCard> {
    ChildNodes::default()
        .quiet(state, DriveIndicatorKey::DiskSpace, DiskSpace::default())
        .toasting(
            state,
            DriveIndicatorKey::DriveHealth,
            AlertWatch::Watched,
            DriveHealthState::default(),
        )
        .quiet(
            state,
            DriveIndicatorKey::DiskReads,
            DiskTransferRate::from(DiskTransferDirection::Read),
        )
        .quiet(
            state,
            DriveIndicatorKey::DiskWrites,
            DiskTransferRate::from(DiskTransferDirection::Write),
        )
}

impl DiskDriveCard {
    #[must_use]
    pub fn new(
        disk: KernelDevice,
        group_key: IndicatorGroupKey,
        name: NodeName,
        occupancy_source: DiskSpaceOccupancySource,
    ) -> Self {
        let state = GroupState::from(group_key);
        Self {
            disk,
            ordinal: DiskOrdinal::OnlyDisk,
            name,
            occupancy_source,
            space: LatestSourceValue::default(),
            activity: LatestSourceValue::default(),
            indicators: drive_indicators(&state),
            state,
        }
    }

    fn input(&self) -> DriveInput<'_> {
        DriveInput {
            disk: &self.disk,
            space: &self.space,
            activity: &self.activity,
            group_state: &self.state,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, DiskDriveMessage> {
        let icon = IconGlyph::from(Phosphor::Cylinder(Weight::Regular))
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

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, DiskDriveMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, DiskDriveMessage> {
        let input = self.input();
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: self.icon_view(config),
                value: self
                    .indicators
                    .value(DriveIndicatorKey::DiskSpace, input, config, clock),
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
        let headline = NodeName::Named(DriveIndicatorKey::DiskSpace.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(),
            config,
            clock,
        )
    }

    fn reconcile_members(&mut self) {
        let Some(occupancy) = self.space.get() else {
            return;
        };
        self.indicators.entries.retain(|key, _entry| match key {
            DriveIndicatorKey::BcachefsMember { partition } => {
                member_devices(occupancy).any(|device| device.partition == *partition)
            }
            _ => true,
        });
        member_devices(occupancy).for_each(|device| {
            self.indicators.renew_quiet(
                &self.state,
                DriveIndicatorKey::BcachefsMember {
                    partition: device.partition.clone(),
                },
                BcachefsMember::new(device.partition.clone()),
            );
        });
    }

    pub fn update(
        &mut self,
        message: DiskDriveMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DiskDriveMessage> {
        match message {
            DiskDriveMessage::Space(delivery) => {
                self.space.receive(*delivery, clock);
                self.reconcile_members();
                let input = DriveInput {
                    disk: &self.disk,
                    space: &self.space,
                    activity: &self.activity,
                    group_state: &self.state,
                };
                self.indicators
                    .all_readings_changed(input, &self.state, config, clock)
            }
            DiskDriveMessage::Activity(delivery) => {
                self.activity.receive(delivery, clock);
                NodeAction::None
            }
            DiskDriveMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = DriveInput {
                    disk: &self.disk,
                    space: &self.space,
                    activity: &self.activity,
                    group_state: &self.state,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            DiskDriveMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<DiskDriveMessage> {
        let space_readers = self.indicators.entries.keys().filter(|key| {
            matches!(
                key,
                DriveIndicatorKey::DiskSpace | DriveIndicatorKey::BcachefsMember { .. }
            )
        });
        let space = match self
            .indicators
            .liveness_among(space_readers.cloned(), &self.state)
        {
            Liveness::Closed => Subscription::none(),
            Liveness::Open | Liveness::Shown => source_subscription(self.occupancy_source.clone())
                .map(|delivery| DiskDriveMessage::Space(Box::new(delivery))),
        };
        let activity = match self.indicators.liveness_among(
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
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
