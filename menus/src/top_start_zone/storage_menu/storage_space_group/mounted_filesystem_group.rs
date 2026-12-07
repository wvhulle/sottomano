use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use corredo::{
    engagement::Engagement,
    popovers::{MenuItem, MenuRow, MenuRowContent, MenuRowEmphasis, MenuRowLayout},
    theming::text_color,
};
use iced::{
    Alignment, Element,
    widget::{Row, row},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::hover_card_source_delivery::AlertWatch,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery, SnapshotSource,
    disk_storage::{
        bcachefs_subvolume_usage::BcachefsSubvolumeUsage, block_filesystem_mounts::FilesystemMount,
        mounted_filesystem_usage::FilesystemUsage,
    },
};
use sottomano_toml_config::Config;

use super::{
    filesystem_properties::{FilesystemProperty, LISTED_PROPERTIES, MountedProperty},
    filesystem_usage::FilesystemSpace,
    snapshot_deletion::{SNAPSHOT_DELETION_NAME, SnapshotDeletionState},
    subvolume_usage::{SubvolumeSpace, SubvolumeUsageFailure},
};
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, GroupState, IndicatorState, NodeAction, NodeCard, NodePlace,
        NodeStateMessage, PanelItem, PanelNode, PinState, Presence, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub fn mount_group_identity(primary_mount_point: &Path) -> IndicatorGroupIdentity {
    IndicatorGroupIdentity::durable(
        IndicatorGroupFamily::StorageSpace,
        primary_mount_point.display().to_string(),
    )
}

#[derive(Default)]
pub struct FilesystemReadings {
    pub usage: SubscribedSnapshot<FilesystemUsage>,
    pub subvolume_usage: SubscribedSnapshot<BcachefsSubvolumeUsage>,
}

#[derive(Clone, Copy)]
pub struct FilesystemRowInput<'input> {
    pub readings: &'input FilesystemReadings,
    pub place: NodePlace,
}

pub struct FilesystemCard {
    pub mount: FilesystemMount,
    pub readings: FilesystemReadings,
    pub filesystem_space: FilesystemSpace,
    pub properties: Vec<MountedProperty>,
    pub subvolumes: BTreeMap<PathBuf, SubvolumeSpace>,
    pub subvolume_failure: SubvolumeUsageFailure,
    pub snapshot_deletion: SnapshotDeletionState,
    pub stored: RestoredStates,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum FilesystemMessage {
    Usage(Box<SnapshotDelivery<FilesystemUsage>>),
    SubvolumeUsage(Box<SnapshotDelivery<BcachefsSubvolumeUsage>>),
    FilesystemSpace(NodeStateMessage),
    Property(FilesystemProperty, NodeStateMessage),
    Subvolume(PathBuf, NodeStateMessage),
    SubvolumeFailure(NodeStateMessage),
    SnapshotDeletion(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for FilesystemMessage {
    fn from(message: NodeStateMessage) -> Self {
        FilesystemMessage::State(message)
    }
}

impl FilesystemCard {
    #[must_use]
    pub fn new(mount: FilesystemMount) -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(mount_group_identity(mount.primary_mount_point()))
        };
        let row_state =
            |name: &'static str| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            readings: FilesystemReadings::default(),
            filesystem_space: FilesystemSpace {
                state: IndicatorState {
                    alerting: AlertDeclaration::Declared,
                    default_watch: AlertWatch::Watched,
                    ..row_state(FilesystemUsage::NAME)
                },
            },
            properties: LISTED_PROPERTIES
                .into_iter()
                .map(|property| MountedProperty {
                    property,
                    state: IndicatorState {
                        alerting: property.alerting(),
                        default_watch: property.watched_by_default(),
                        ..row_state(property.title())
                    },
                })
                .collect(),
            subvolumes: BTreeMap::new(),
            subvolume_failure: SubvolumeUsageFailure {
                state: row_state(BcachefsSubvolumeUsage::NAME),
            },
            snapshot_deletion: SnapshotDeletionState {
                state: row_state(SNAPSHOT_DELETION_NAME),
            },
            stored: RestoredStates::Unrestored,
            mount,
            state,
        }
    }

    pub fn name(&self) -> NodeName {
        NodeName::Named(format!("Filesystem {}", self.mount.primary_mount_point().display()).into())
    }

    fn row_input(&self, place: NodePlace) -> FilesystemRowInput<'_> {
        FilesystemRowInput {
            readings: &self.readings,
            place,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, FilesystemMessage> {
        IconGlyph::from(Phosphor::Archive(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, FilesystemMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_row_state| true,
            IndicatorState::menu_item,
        )
    }

    fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, FilesystemMessage>) -> Placed,
    ) -> Vec<Placed> {
        let property_rows = self
            .properties
            .iter()
            .filter(|mounted_property| {
                mounted_property.presence(&self.readings) == Presence::Listed
                    && shown(&mounted_property.state)
            })
            .map(|mounted_property| {
                let property = mounted_property.property;
                placed(
                    &mounted_property.state,
                    mounted_property
                        .view(config, clock, self.row_input(place))
                        .map(move |message| FilesystemMessage::Property(property, message)),
                )
            });
        let subvolume_rows = self
            .subvolumes
            .iter()
            .filter(|(_, row_node)| shown(&row_node.state))
            .map(|(path, subvolume)| {
                let subvolume_path = path.clone();
                placed(
                    &subvolume.state,
                    subvolume
                        .view(config, clock, self.row_input(place))
                        .map(move |message| {
                            FilesystemMessage::Subvolume(subvolume_path.clone(), message)
                        }),
                )
            });
        [shown(&self.filesystem_space.state).then(|| {
            placed(
                &self.filesystem_space.state,
                self.filesystem_space
                    .view(config, clock, self.row_input(place))
                    .map(FilesystemMessage::FilesystemSpace),
            )
        })]
        .into_iter()
        .flatten()
        .chain(property_rows)
        .chain(subvolume_rows)
        .chain(
            [
                (self.subvolume_failure.presence(&self.readings) == Presence::Listed
                    && shown(&self.subvolume_failure.state))
                .then(|| {
                    placed(
                        &self.subvolume_failure.state,
                        self.subvolume_failure
                            .view(config, clock, self.row_input(place))
                            .map(FilesystemMessage::SubvolumeFailure),
                    )
                }),
                (self.snapshot_deletion.presence(&self.readings) == Presence::Listed
                    && shown(&self.snapshot_deletion.state))
                .then(|| {
                    placed(
                        &self.snapshot_deletion.state,
                        self.snapshot_deletion
                            .view(config, clock, self.row_input(place))
                            .map(FilesystemMessage::SnapshotDeletion),
                    )
                }),
            ]
            .into_iter()
            .flatten(),
        )
        .collect()
    }

    pub fn card(&self, row_name: &NodeName, config: &Config) -> NodeCard {
        let headline_name = self.filesystem_space.name();
        let row_name = self.state.headline_row(row_name, &headline_name);
        let readings = &self.readings;
        match row_name {
            name if *name == self.filesystem_space.name() => NodeCard::described(
                self.filesystem_space.sections(readings),
                &self
                    .filesystem_space
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.subvolume_failure.name() => NodeCard::described(
                self.subvolume_failure.sections(readings),
                &self
                    .subvolume_failure
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name if *name == self.snapshot_deletion.name() => NodeCard::described(
                self.snapshot_deletion.sections(readings),
                &self
                    .snapshot_deletion
                    .gestures(config, self.row_input(NodePlace::PanelItem)),
            ),
            name => self
                .properties
                .iter()
                .find(|mounted_property| mounted_property.name() == *name)
                .map(|mounted_property| {
                    NodeCard::described(
                        mounted_property.sections(readings),
                        &mounted_property.gestures(config, self.row_input(NodePlace::PanelItem)),
                    )
                })
                .or_else(|| {
                    self.subvolumes
                        .values()
                        .find(|subvolume| subvolume.name() == *name)
                        .map(|subvolume| {
                            NodeCard::described(
                                subvolume.sections(readings),
                                &subvolume.gestures(config, self.row_input(NodePlace::PanelItem)),
                            )
                        })
                })
                .unwrap_or_else(|| NodeCard::default()),
        }
    }
}

impl PanelNode for FilesystemCard {
    type Message = FilesystemMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, FilesystemMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.filesystem_space.value_view(config, &self.readings))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| {
                        PanelItem::new(self.view(
                            config,
                            clock,
                            NodePlace::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                    })
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |row_state| row_state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => row![
                self.icon_view(config),
                self.filesystem_space.value_view(config, &self.readings)
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: FilesystemMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<FilesystemMessage> {
        match message {
            FilesystemMessage::Usage(delivery) => {
                self.readings.usage.receive(*delivery, clock);
                self.usage_alerts(config, clock)
            }
            FilesystemMessage::SubvolumeUsage(delivery) => {
                self.readings.subvolume_usage.receive(*delivery, clock);
                self.reconcile_subvolumes();
                NodeAction::None
            }
            FilesystemMessage::FilesystemSpace(message) => self
                .filesystem_space
                .update(message, config, clock)
                .map(FilesystemMessage::FilesystemSpace),
            FilesystemMessage::Property(property, message) => {
                self.properties_update(&[property], &message, config, clock)
            }
            FilesystemMessage::Subvolume(path, message) => {
                self.subvolumes_update(&[path], &message, config, clock)
            }
            FilesystemMessage::SubvolumeFailure(message) => self
                .subvolume_failure
                .update(message, config, clock)
                .map(FilesystemMessage::SubvolumeFailure),
            FilesystemMessage::SnapshotDeletion(message) => self
                .snapshot_deletion
                .update(message, config, clock)
                .map(FilesystemMessage::SnapshotDeletion),
            FilesystemMessage::State(NodeStateMessage::Restore(stored)) => {
                self.stored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored.into(), self.to_rows(&message, config, clock)])
            }
            FilesystemMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed.into(), self.to_rows(&inherit, config, clock)])
            }
        }
    }
}
