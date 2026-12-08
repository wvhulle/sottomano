use std::{collections::BTreeMap, mem};

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::superscripted,
    node_tree::{
        AlertDeclaration, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction,
        NodeStateMessage, PanelItem, PanelNode, PinState, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::{AlertWatch, HoverCard},
    indicator_group_identity::{IndicatorGroupIdentity, NodeName},
    shell_theme::{
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    disk_storage::{
        block_filesystem_mounts::KernelDevice,
        disk_io_activity::{DiskActivity, DiskTransferDirection},
        drive_temperature_health::DriveHealth,
        whole_disk_space_occupancy::{DiskOccupancyInputs, DiskSpaceOccupancy},
    },
};
use sottomano_toml_config::Config;

use super::{
    bcachefs_member::{BcachefsMember, member_devices},
    disk_space::DiskSpace,
    disk_transfer::{DiskTransferRate, transfer_row_name},
    drive_health::{DriveHealthMessage, DriveHealthState},
};

#[derive(Default)]
pub struct DiskReadings {
    pub space: SubscribedSnapshot<DiskSpaceOccupancy>,
    pub activity: SubscribedSnapshot<DiskActivity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskOrdinal {
    OnlyDisk,
    Numbered(usize),
}

pub struct DiskDriveCard {
    pub disk: KernelDevice,
    pub ordinal: DiskOrdinal,
    pub name: NodeName,
    pub occupancy_inputs: DiskOccupancyInputs,
    pub readings: DiskReadings,
    pub disk_space: DiskSpace,
    pub bcachefs_members: BTreeMap<String, BcachefsMember>,
    pub drive_health: DriveHealthState,
    pub disk_reads: DiskTransferRate,
    pub disk_writes: DiskTransferRate,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum DiskDriveMessage {
    Space(Box<SnapshotFetch<DiskSpaceOccupancy>>),
    Activity(SnapshotFetch<DiskActivity>),
    DiskSpace(NodeStateMessage),
    BcachefsMember(String, NodeStateMessage),
    DriveHealth(DriveHealthMessage),
    DiskReads(NodeStateMessage),
    DiskWrites(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for DiskDriveMessage {
    fn from(message: NodeStateMessage) -> Self {
        DiskDriveMessage::State(message)
    }
}

impl DiskDriveCard {
    #[must_use]
    pub fn new(
        disk: KernelDevice,
        identity: IndicatorGroupIdentity,
        name: NodeName,
        occupancy_inputs: DiskOccupancyInputs,
    ) -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(identity)
        };
        let row_state = |name: NodeName| IndicatorState::from(state.row_key(name));
        Self {
            disk,
            ordinal: DiskOrdinal::OnlyDisk,
            name,
            occupancy_inputs,
            readings: DiskReadings::default(),
            disk_space: DiskSpace {
                state: row_state(NodeName::fixed(DiskSpaceOccupancy::NAME)),
            },
            bcachefs_members: BTreeMap::new(),
            drive_health: DriveHealthState {
                health: SubscribedSnapshot::default(),
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    default_watch: AlertWatch::Watched,
                    ..row_state(NodeName::fixed(DriveHealth::NAME))
                },
            },
            disk_reads: DiskTransferRate {
                direction: DiskTransferDirection::Read,
                state: row_state(transfer_row_name(DiskTransferDirection::Read)),
            },
            disk_writes: DiskTransferRate {
                direction: DiskTransferDirection::Write,
                state: row_state(transfer_row_name(DiskTransferDirection::Write)),
            },
            stored: RestoredStates::Unrestored,
            state,
        }
    }

    fn row_input(&self) -> &'_ DiskReadings {
        &self.readings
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
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_row_state| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, DiskDriveMessage>) -> Placed,
    ) -> Vec<Placed> {
        let member_rows = self
            .bcachefs_members
            .iter()
            .filter(|(_, row_node)| shown(&row_node.state))
            .map(|(partition, member)| {
                let member_key = partition.clone();
                placed(
                    &member.state,
                    member
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(move |message| {
                            DiskDriveMessage::BcachefsMember(member_key.clone(), message)
                        }),
                )
            });
        [shown(&self.disk_space.state).then(|| {
            placed(
                &self.disk_space.state,
                self.disk_space
                    .view(config, clock, place, self.row_input(), &self.state)
                    .map(DiskDriveMessage::DiskSpace),
            )
        })]
        .into_iter()
        .flatten()
        .chain(member_rows)
        .chain(
            [
                shown(&self.drive_health.state).then(|| {
                    placed(
                        &self.drive_health.state,
                        self.drive_health
                            .view(config, clock, place, (), &self.state)
                            .map(DiskDriveMessage::DriveHealth),
                    )
                }),
                shown(&self.disk_reads.state).then(|| {
                    placed(
                        &self.disk_reads.state,
                        self.disk_reads
                            .view(config, clock, place, self.row_input(), &self.state)
                            .map(DiskDriveMessage::DiskReads),
                    )
                }),
                shown(&self.disk_writes.state).then(|| {
                    placed(
                        &self.disk_writes.state,
                        self.disk_writes
                            .view(config, clock, place, self.row_input(), &self.state)
                            .map(DiskDriveMessage::DiskWrites),
                    )
                }),
            ]
            .into_iter()
            .flatten(),
        )
        .collect()
    }

    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> Option<HoverCard> {
        let headline_name = self.disk_space.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.disk_space.name() => {
                Some(
                    self.disk_space
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.drive_health.name() => {
                Some(self.drive_health.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.disk_reads.name() => {
                Some(
                    self.disk_reads
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.disk_writes.name() => {
                Some(
                    self.disk_writes
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name => self
                .bcachefs_members
                .values()
                .find(|member| member.name() == *name)
                .map(|member| member.hover_card(config, clock, self.row_input(), &self.state)),
        }
    }

    fn members_update(
        &mut self,
        partitions: &[String],
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DiskDriveMessage> {
        NodeAction::Batch(
            partitions
                .iter()
                .filter_map(|partition| {
                    let member = self.bcachefs_members.get_mut(partition)?;
                    let member_key = partition.clone();
                    Some(
                        member
                            .update(message.clone(), config, clock, &self.state)
                            .map(move |message| {
                                DiskDriveMessage::BcachefsMember(member_key.clone(), message)
                            }),
                    )
                })
                .collect(),
        )
    }

    fn receive_space(&mut self, config: &Config, clock: Clock) -> NodeAction<DiskDriveMessage> {
        let Some(occupancy) = self.readings.space.get() else {
            return NodeAction::None;
        };
        let mut previous_members = mem::take(&mut self.bcachefs_members);
        let group_state = &self.state;
        let stored = &self.stored;
        self.bcachefs_members = member_devices(occupancy)
            .map(|device| {
                let partition = device.partition.clone();
                let member = previous_members.remove(&partition).unwrap_or_else(|| {
                    let mut fresh_state = IndicatorState {
                        alerting: AlertDeclaration::Declared,
                        ..IndicatorState::from(
                            group_state.row_key(NodeName::Named(partition.clone().into())),
                        )
                    };
                    stored.prepare(&mut fresh_state);
                    BcachefsMember {
                        partition: partition.clone(),
                        state: fresh_state,
                    }
                });
                (partition, member)
            })
            .collect();
        NodeAction::Batch(
            member_devices(occupancy)
                .filter_map(|device| {
                    let member = self.bcachefs_members.get(&device.partition)?;
                    let member_key = device.partition.clone();
                    Some(
                        member
                            .state
                            .raised(
                                member.member_alert(device),
                                &member.name(),
                                config,
                                clock,
                                &self.state,
                            )
                            .map(move |message| {
                                DiskDriveMessage::BcachefsMember(member_key.clone(), message)
                            }),
                    )
                })
                .collect(),
        )
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<DiskDriveMessage> {
        let partitions: Vec<String> = self.bcachefs_members.keys().cloned().collect();
        NodeAction::Batch(vec![
            self.disk_space
                .update(message.clone(), config, clock, &self.state)
                .map(DiskDriveMessage::DiskSpace),
            self.drive_health
                .update(
                    DriveHealthMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(DiskDriveMessage::DriveHealth),
            self.disk_reads
                .update(message.clone(), config, clock, &self.state)
                .map(DiskDriveMessage::DiskReads),
            self.disk_writes
                .update(message.clone(), config, clock, &self.state)
                .map(DiskDriveMessage::DiskWrites),
            self.members_update(&partitions, message, config, clock),
        ])
    }
}

impl PanelNode for DiskDriveCard {
    type Message = DiskDriveMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, DiskDriveMessage> {
        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name.to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(DiskSpace::value_view(config, &self.readings))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                            (),
                            (),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        DrawPlacement::PanelItem,
                        |row_state| row_state.effective_pin(&self.state) == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::Handle(_) => row![
                self.icon_view(config),
                DiskSpace::value_view(config, &self.readings)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: DiskDriveMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<DiskDriveMessage> {
        match message {
            DiskDriveMessage::Space(delivery) => {
                self.readings.space.receive(*delivery, clock);
                self.receive_space(config, clock)
            }
            DiskDriveMessage::Activity(delivery) => {
                self.readings.activity.receive(delivery, clock);
                NodeAction::None
            }
            DiskDriveMessage::DiskSpace(message) => self
                .disk_space
                .update(message, config, clock, &self.state)
                .map(DiskDriveMessage::DiskSpace),
            DiskDriveMessage::BcachefsMember(partition, message) => {
                self.members_update(&[partition], &message, config, clock)
            }
            DiskDriveMessage::DriveHealth(message) => self
                .drive_health
                .update(message, config, clock, &self.state)
                .map(DiskDriveMessage::DriveHealth),
            DiskDriveMessage::DiskReads(message) => self
                .disk_reads
                .update(message, config, clock, &self.state)
                .map(DiskDriveMessage::DiskReads),
            DiskDriveMessage::DiskWrites(message) => self
                .disk_writes
                .update(message, config, clock, &self.state)
                .map(DiskDriveMessage::DiskWrites),
            DiskDriveMessage::State(NodeStateMessage::Restore(stored)) => {
                self.stored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            DiskDriveMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
