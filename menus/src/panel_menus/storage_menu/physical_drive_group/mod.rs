mod drive_discovery_row;
use iced::Element;
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::IndicatorGroupIdentity,
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use self::{
    bcachefs_member_row::BcachefsMemberRow,
    disk_space_row::DiskSpaceRow,
    disk_transfer_row::{DiskActivityRow, DiskTransferRow},
    drive_discovery_row::DriveDiscoveryRow,
    drive_health_row::DriveHealthRow,
};
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::menu_routing::PanelMenusMessage,
};
mod bcachefs_member_row;
mod disk_group_rows;

use disk_group_rows::disk_group_identity;
mod disk_space_row;
mod disk_transfer_row;
mod drive_health_row;

use std::collections::BTreeMap;

use iced::{Subscription, Task};
use maud::html;
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupTitle},
    notification_toasts::membership_changes::{MemberBaseline, membership_changes},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    desktop_notifications::spec_categories::NotificationCategory,
    disk_storage::{
        block_filesystem_mounts::{BlockFilesystemDiscovery, KernelDevice},
        disk_io_activity::DiskActivity,
        drive_temperature_health::{DriveHealth, DriveHealthInputs},
        whole_disk_space_occupancy::{DiskOccupancyInputs, DiskSpaceOccupancy},
    },
};
use sottomano_toml_config::{
    event_sounds::PresenceSounds, panel_menus::hardware_menu::temperature_sensors::SensorConfig,
};

use crate::{
    group_indicators::{
        group_indicator::GroupIndicator,
        group_notices::{GroupUpdate, ShellNotice},
        indicator_group_interaction::IndicatorGroupInteraction,
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::storage_menu::block_filesystem_discovery_indicator::{
        block_filesystem_discovery_hover_card, block_filesystem_discovery_indicator,
    },
};

const HARD_DRIVES_GLYPH: Phosphor = Phosphor::HardDrives(Weight::Regular);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriveSource {
    MountDiscovery,
    Space(String),
    Activity(String),
    Health(String),
}

#[derive(Default)]
pub struct PhysicalDiskSamples {
    space: SubscribedSnapshot<DiskSpaceOccupancy>,
    activity: SubscribedSnapshot<DiskActivity>,
    drive_health: SubscribedSnapshot<DriveHealth>,
}

fn kernel_name_title(disk: &KernelDevice) -> IndicatorGroupTitle {
    IndicatorGroupTitle::Named(
        format!(
            "{} {}",
            IndicatorGroupFamily::PhysicalDrive.title(),
            disk.name
        )
        .into(),
    )
}

#[derive(Default)]
pub struct PhysicalDriveGroup {
    discovery: SubscribedSnapshot<BlockFilesystemDiscovery>,
    disks: BTreeMap<KernelDevice, PhysicalDiskSamples>,
}

#[derive(Debug)]
pub enum DriveMessage {
    Discovered(SnapshotDelivery<BlockFilesystemDiscovery>),
    DiskSpace(KernelDevice, Box<SnapshotDelivery<DiskSpaceOccupancy>>),
    DiskActivity(KernelDevice, SnapshotDelivery<DiskActivity>),
    DriveHealth(KernelDevice, SnapshotDelivery<DriveHealth>),
}

#[derive(Debug, Clone)]
pub enum DriveInteraction {
    Refresh(DriveSource),
}

impl PhysicalDriveGroup {
    pub fn subscription(&self, drive_sensor: &SensorConfig) -> Subscription<DriveMessage> {
        let per_disk = self.disks.keys().map(|disk| {
            snapshot_subscription::<DriveHealth>(DriveHealthInputs {
                disk: disk.clone(),
                sensor: drive_sensor.clone(),
            })
            .with(disk.clone())
            .map(|(disk, sample)| DriveMessage::DriveHealth(disk, sample))
        });
        Subscription::batch(
            [snapshot_subscription::<BlockFilesystemDiscovery>(()).map(DriveMessage::Discovered)]
                .into_iter()
                .chain(per_disk),
        )
    }

    fn refresh(&self, source: &DriveSource, drive_sensor: &SensorConfig) -> Task<DriveMessage> {
        let disk_named = |name: &String| self.disks.keys().find(|disk| &disk.name == name).cloned();
        let discover =
            || first_delivery::<BlockFilesystemDiscovery>(()).map(DriveMessage::Discovered);
        match source {
            DriveSource::MountDiscovery => discover(),
            DriveSource::Space(name) => {
                let Some(disk) = disk_named(name) else {
                    return discover();
                };
                first_delivery::<DiskSpaceOccupancy>(self.occupancy_inputs(&disk))
                    .map(move |sample| DriveMessage::DiskSpace(disk.clone(), Box::new(sample)))
            }
            DriveSource::Activity(name) => {
                let Some(disk) = disk_named(name) else {
                    return discover();
                };
                first_delivery::<DiskActivity>(disk.clone())
                    .map(move |sample| DriveMessage::DiskActivity(disk.clone(), sample))
            }
            DriveSource::Health(name) => {
                let Some(disk) = disk_named(name) else {
                    return discover();
                };
                first_delivery::<DriveHealth>(DriveHealthInputs {
                    disk: disk.clone(),
                    sensor: drive_sensor.clone(),
                })
                .map(move |sample| DriveMessage::DriveHealth(disk.clone(), sample))
            }
        }
    }

    pub fn update(
        &mut self,
        msg: DriveMessage,
        clock: Clock,
        sounds: &PresenceSounds,
    ) -> GroupUpdate<DriveMessage> {
        match msg {
            DriveMessage::Discovered(sample) => {
                return GroupUpdate::from(Task::none())
                    .with_notices(self.receive_discovery(sample, clock, sounds));
            }
            DriveMessage::DiskSpace(disk, sample) => {
                if let Some(samples) = self.disks.get_mut(&disk) {
                    samples.space.receive(*sample, clock);
                }
            }
            DriveMessage::DiskActivity(disk, sample) => {
                if let Some(samples) = self.disks.get_mut(&disk) {
                    samples.activity.receive(sample, clock);
                }
            }
            DriveMessage::DriveHealth(disk, sample) => {
                if let Some(samples) = self.disks.get_mut(&disk) {
                    samples.drive_health.receive(sample, clock);
                }
            }
        }
        GroupUpdate::from(Task::none())
    }

    fn receive_discovery(
        &mut self,
        sample: SnapshotDelivery<BlockFilesystemDiscovery>,
        clock: Clock,
        sounds: &PresenceSounds,
    ) -> Vec<ShellNotice> {
        let baseline = match self.discovery.get() {
            Some(_) => MemberBaseline::Delivered(self.disks.keys().cloned().collect()),
            None => MemberBaseline::Awaiting,
        };
        self.discovery.receive(sample, clock);
        let Some(discovery) = self.discovery.get() else {
            return Vec::new();
        };
        self.disks = discovery
            .whole_disks()
            .into_iter()
            .map(|disk| {
                let samples = self.disks.remove(&disk).unwrap_or_default();
                (disk, samples)
            })
            .collect();
        let current_disks: Vec<KernelDevice> = self.disks.keys().cloned().collect();
        let changes = membership_changes(&baseline, &current_disks, |disk| disk.name.clone());
        let disk_notice = |disk: &KernelDevice, summary_text, category| {
            let drive_name = discovery
                .drive_models
                .get(disk)
                .map_or_else(|| disk.name.clone(), Clone::clone);
            ShellNotice::new(
                IndicatorGroupFamily::PhysicalDrive,
                HARD_DRIVES_GLYPH.into(),
                summary_text,
                category,
                IndicatorGroupInteraction::expand_group(disk_group_identity(disk)),
            )
            .with_body(html! { (drive_name) })
        };
        let appeared = changes.appeared.iter().map(|disk| {
            disk_notice(disk, "Drive connected", NotificationCategory::DeviceAdded)
                .with_sound(&sounds.appeared)
        });
        let disappeared = changes.disappeared.iter().map(|disk| {
            disk_notice(
                disk,
                "Drive disconnected",
                NotificationCategory::DeviceRemoved,
            )
            .with_sound(&sounds.disappeared)
        });
        appeared.chain(disappeared).collect()
    }

    pub fn interact(
        &mut self,
        interaction: DriveInteraction,
        drive_sensor: &SensorConfig,
    ) -> Task<DriveMessage> {
        let DriveInteraction::Refresh(source) = interaction;
        self.refresh(&source, drive_sensor)
    }

    fn disk_group_title(&self, disk: &KernelDevice) -> IndicatorGroupTitle {
        match self
            .discovery
            .get()
            .and_then(|discovery| discovery.drive_models.get(disk))
        {
            Some(model) => IndicatorGroupTitle::Named(model.clone().into()),
            None => kernel_name_title(disk),
        }
    }

    pub(super) fn occupancy_inputs(&self, disk: &KernelDevice) -> DiskOccupancyInputs {
        DiskOccupancyInputs {
            disk: disk.clone(),
            filesystems: self
                .discovery
                .get()
                .map(|discovery| discovery.filesystems.clone())
                .unwrap_or_default(),
        }
    }

    fn mount_discovery_indicator<'view>(
        &'view self,
        discovery_row: GroupIndicator<'view>,
    ) -> GroupIndicator<'view> {
        discovery_row
            .with_hover_card(Box::new(move |_| {
                self.discovery
                    .sections_described_by(block_filesystem_discovery_hover_card)
            }))
            .refreshed_by(DriveInteraction::Refresh(DriveSource::MountDiscovery))
    }
}

fn refresh_activity(disk: &KernelDevice) -> DriveInteraction {
    DriveInteraction::Refresh(DriveSource::Activity(disk.name.clone()))
}

#[derive(Clone, Copy)]
pub struct DiskGroupNode<'model> {
    pub drives: &'model PhysicalDriveGroup,
    pub disk: &'model KernelDevice,
    pub samples: &'model PhysicalDiskSamples,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> DiskGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        disk_group_identity(self.disk)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        self.drives.disk_group_title(self.disk)
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::instance(
            self.identity(),
            self.title(),
            self.drives.disk_space_headline(self.disk, self.samples),
        )
    }
}

impl<'model> PanelNode<'model> for DiskGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        snapshot_subscription::<DiskSpaceOccupancy>(self.drives.occupancy_inputs(self.disk))
            .with(self.disk.clone())
            .map(|(disk, sample)| DriveMessage::DiskSpace(disk, Box::new(sample)))
            .map(PanelMenusMessage::from)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, _clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let drives = self.drives;
        let disk = self.disk;
        let samples = self.samples;
        let locale = self.config.calendar.locale;
        drives
            .disk_space_rows(disk, samples)
            .into_iter()
            .map(|indicator| Box::new(DiskSpaceRow { group, indicator }) as BoxedNode<'model>)
            .chain(
                PhysicalDriveGroup::bcachefs_member_rows(disk, samples, locale)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(BcachefsMemberRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                PhysicalDriveGroup::drive_health_rows(disk, samples)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(DriveHealthRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                PhysicalDriveGroup::disk_activity_rows(disk, samples)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(DiskActivityRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain(
                PhysicalDriveGroup::disk_transfer_rows(disk, samples)
                    .into_iter()
                    .map(|indicator| {
                        Box::new(DiskTransferRow { group, indicator }) as BoxedNode<'model>
                    }),
            )
            .chain([Box::new(SourceNode {
                key: NodeKey::Source {
                    owner: Box::new(self.key()),
                    source: DiskActivity::NAME,
                },
                liveness: Liveness::Pinned,
                subscribe: move || {
                    snapshot_subscription::<DiskActivity>(group.disk.clone())
                        .with(group.disk.clone())
                        .map(|(disk, sample)| DriveMessage::DiskActivity(disk, sample))
                        .map(PanelMenusMessage::from)
                },
            }) as BoxedNode<'model>])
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
pub struct DriveDiscoveryGroupNode<'model> {
    pub drives: &'model PhysicalDriveGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> DriveDiscoveryGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::PhysicalDrive)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::PhysicalDrive.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::PhysicalDrive,
            self.drives
                .mount_discovery_indicator(self.drives.discovery.indicator(
                    |held_snapshot| block_filesystem_discovery_indicator(held_snapshot),
                    HARD_DRIVES_GLYPH.into(),
                ))
                .with_headline_glyph(Phosphor::Cylinder(Weight::Regular).into()),
        )
    }
}

impl<'model> PanelNode<'model> for DriveDiscoveryGroupNode<'model> {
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
        let drives = self.drives;
        drives
            .discovery
            .indicator_rows(
                |held_snapshot| vec![block_filesystem_discovery_indicator(held_snapshot)],
                HARD_DRIVES_GLYPH.into(),
            )
            .into_iter()
            .map(|discovery_row| drives.mount_discovery_indicator(discovery_row))
            .into_iter()
            .map(|indicator| Box::new(DriveDiscoveryRow { group, indicator }) as BoxedNode<'model>)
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

impl PhysicalDriveGroup {
    pub fn group_nodes<'model>(
        &'model self,
        config: &'model Config,
        node_states: &'model GroupMenuState,
    ) -> Vec<BoxedNode<'model>> {
        if self.disks.is_empty() {
            return vec![Box::new(DriveDiscoveryGroupNode {
                drives: self,
                config,
                node_states,
            })];
        }
        self.disks
            .iter()
            .map(|(disk, samples)| {
                Box::new(DiskGroupNode {
                    drives: self,
                    disk,
                    samples,
                    config,
                    node_states,
                }) as BoxedNode<'model>
            })
            .collect()
    }
}
