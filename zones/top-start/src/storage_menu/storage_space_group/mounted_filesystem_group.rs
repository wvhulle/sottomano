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
use sottomano_panel_nodes::group_indicators::{
    node_tree::{
        AlertDeclaration, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode, PinState, Presence, RestoredStates,
    },
    subscribed_snapshot::SubscribedSnapshot,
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
    SnapshotFetch, SnapshotSource,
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
    Usage(Box<SnapshotFetch<FilesystemUsage>>),
    SubvolumeUsage(Box<SnapshotFetch<BcachefsSubvolumeUsage>>),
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

    pub(super) fn row_input(&self) -> &'_ FilesystemReadings {
        &self.readings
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
                        .view(config, clock, place, self.row_input(), &self.state)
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
                        .view(config, clock, place, self.row_input(), &self.state)
                        .map(move |message| {
                            FilesystemMessage::Subvolume(subvolume_path.clone(), message)
                        }),
                )
            });
        [shown(&self.filesystem_space.state).then(|| {
            placed(
                &self.filesystem_space.state,
                self.filesystem_space
                    .view(config, clock, place, self.row_input(), &self.state)
                    .map(FilesystemMessage::FilesystemSpace),
            )
        })]
        .into_iter()
        .flatten()
        .chain(property_rows)
        .chain(subvolume_rows)
        .chain(
            [
                (self.presence_of_subvolume_failure() == Presence::Listed
                    && shown(&self.subvolume_failure.state))
                .then(|| {
                    placed(
                        &self.subvolume_failure.state,
                        self.subvolume_failure
                            .view(config, clock, place, self.row_input(), &self.state)
                            .map(FilesystemMessage::SubvolumeFailure),
                    )
                }),
                (SnapshotDeletionState::presence(&self.readings) == Presence::Listed
                    && shown(&self.snapshot_deletion.state))
                .then(|| {
                    placed(
                        &self.snapshot_deletion.state,
                        self.snapshot_deletion
                            .view(config, clock, place, self.row_input(), &self.state)
                            .map(FilesystemMessage::SnapshotDeletion),
                    )
                }),
            ]
            .into_iter()
            .flatten(),
        )
        .collect()
    }

    pub fn presence_of_subvolume_failure(&self) -> Presence {
        let readings = &self.readings;
        match readings.subvolume_usage.failure() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
}

impl PanelNode for FilesystemCard {
    type Message = FilesystemMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, FilesystemMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, FilesystemMessage> {
            IconGlyph::from(Phosphor::Archive(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(FilesystemSpace::value_view(config, &self.readings))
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
                icon_view(config),
                FilesystemSpace::value_view(config, &self.readings)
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
        _parent_state: Self::ParentState<'_>,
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
                .update(message, config, clock, &self.state)
                .map(FilesystemMessage::FilesystemSpace),
            FilesystemMessage::Property(property, message) => {
                self.properties_update(&[property], &message, config, clock)
            }
            FilesystemMessage::Subvolume(path, message) => {
                self.subvolumes_update(&[path], &message, config, clock)
            }
            FilesystemMessage::SubvolumeFailure(message) => self
                .subvolume_failure
                .update(message, config, clock, &self.state)
                .map(FilesystemMessage::SubvolumeFailure),
            FilesystemMessage::SnapshotDeletion(message) => self
                .snapshot_deletion
                .update(message, config, clock, &self.state)
                .map(FilesystemMessage::SnapshotDeletion),
            FilesystemMessage::State(NodeStateMessage::Restore(stored)) => {
                self.stored = RestoredStates::Restored(stored.clone());
                let message = NodeStateMessage::Restore(stored);
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            FilesystemMessage::State(message) => {
                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }
}
