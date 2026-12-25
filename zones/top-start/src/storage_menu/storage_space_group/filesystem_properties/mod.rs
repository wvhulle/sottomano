use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_drawing::badged,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, Liveness, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence, ToastingState, WatchSetting,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent,
            shown_hover_card::{AlertWatch, HoverCard},
        },
        latest_source_value::LatestSourceValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::disk_storage::mounted_filesystem_usage::{
    Filesystem, FilesystemUsage, FilesystemUsageSource,
};
use sottomano_toml_config::{Config, severity::Severity};

use self::{
    compression_setting::CompressionSettingIndicator,
    ext4_error_count::Ext4ErrorCountIndicator,
    ext4_lifetime_writes::Ext4LifetimeWritesIndicator,
    inode_usage::{INODES_NAME, InodeUsageIndicator},
    metadata_room::{METADATA_ROOM_NAME, MetadataRoomIndicator},
    mount_access::MountAccessIndicator,
    volume_identity::VolumeIdentityIndicator,
};

mod compression_setting;
mod ext4_error_count;
mod ext4_lifetime_writes;
mod inode_usage;
mod metadata_room;
mod mount_access;
mod volume_identity;

pub const LISTED_PROPERTIES: [FilesystemProperty; 7] = [
    FilesystemProperty::Mount,
    FilesystemProperty::Volume,
    FilesystemProperty::Inodes,
    FilesystemProperty::MetadataRoom,
    FilesystemProperty::Compression,
    FilesystemProperty::Ext4Errors,
    FilesystemProperty::Ext4Writes,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesystemProperty {
    Mount,
    Volume,
    Inodes,
    MetadataRoom,
    Compression,
    Ext4Errors,
    Ext4Writes,
}

impl FilesystemProperty {
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            FilesystemProperty::Mount => "Mount",
            FilesystemProperty::Volume => "Volume",
            FilesystemProperty::Inodes => INODES_NAME,
            FilesystemProperty::MetadataRoom => METADATA_ROOM_NAME,
            FilesystemProperty::Compression => "Compression",
            FilesystemProperty::Ext4Errors => "Recorded errors",
            FilesystemProperty::Ext4Writes => "Writes",
        }
    }

    #[must_use]
    pub fn mounted(self, indicator: IndicatorState) -> MountedProperty {
        let state = match self {
            FilesystemProperty::Inodes | FilesystemProperty::MetadataRoom => {
                MountedPropertyState::Toasting(ToastingState {
                    indicator,
                    watch: WatchSetting::Unset,
                    default_watch: AlertWatch::Watched,
                })
            }
            FilesystemProperty::Mount
            | FilesystemProperty::Volume
            | FilesystemProperty::Compression
            | FilesystemProperty::Ext4Errors
            | FilesystemProperty::Ext4Writes => MountedPropertyState::Silent(indicator),
        };
        MountedProperty {
            property: self,
            state,
        }
    }

    fn row(self, usage: &FilesystemUsage) -> Option<FilesystemPropertyIndicator<'_>> {
        match (self, &usage.filesystem) {
            (FilesystemProperty::Mount, _) => {
                Some(FilesystemPropertyIndicator::Mount(MountAccessIndicator {
                    usage,
                }))
            }
            (FilesystemProperty::Volume, _) if !usage.volume.properties.is_empty() => Some(
                FilesystemPropertyIndicator::Volume(VolumeIdentityIndicator { usage }),
            ),
            (
                FilesystemProperty::Inodes,
                Filesystem::Ext4 { inodes, .. } | Filesystem::Xfs { inodes },
            ) if inodes.total > 0 => {
                Some(FilesystemPropertyIndicator::Inodes(InodeUsageIndicator {
                    inodes: *inodes,
                }))
            }
            (FilesystemProperty::MetadataRoom, Filesystem::Btrfs(space)) => Some(
                FilesystemPropertyIndicator::MetadataRoom(MetadataRoomIndicator::Btrfs(space)),
            ),
            (FilesystemProperty::MetadataRoom, Filesystem::Bcachefs(space)) => Some(
                FilesystemPropertyIndicator::MetadataRoom(MetadataRoomIndicator::Bcachefs(space)),
            ),
            (FilesystemProperty::Compression, Filesystem::Btrfs(space)) => {
                enabled_compression(CompressionSettingIndicator::Btrfs(&space.compression))
            }
            (FilesystemProperty::Compression, Filesystem::Bcachefs(space)) => {
                enabled_compression(CompressionSettingIndicator::Bcachefs(space))
            }
            (FilesystemProperty::Ext4Errors, Filesystem::Ext4 { counters, .. }) => Some(
                FilesystemPropertyIndicator::Ext4Errors(Ext4ErrorCountIndicator {
                    recorded_errors: counters.recorded_errors,
                }),
            ),
            (FilesystemProperty::Ext4Writes, Filesystem::Ext4 { counters, .. }) => Some(
                FilesystemPropertyIndicator::Ext4Writes(Ext4LifetimeWritesIndicator {
                    counters: *counters,
                }),
            ),
            _ => None,
        }
    }
}

fn enabled_compression(
    compression_indicator: CompressionSettingIndicator<'_>,
) -> Option<FilesystemPropertyIndicator<'_>> {
    compression_indicator
        .is_enabled()
        .then_some(FilesystemPropertyIndicator::Compression(
            compression_indicator,
        ))
}

enum FilesystemPropertyIndicator<'view> {
    Mount(MountAccessIndicator<'view>),
    Volume(VolumeIdentityIndicator<'view>),
    Inodes(InodeUsageIndicator),
    MetadataRoom(MetadataRoomIndicator<'view>),
    Compression(CompressionSettingIndicator<'view>),
    Ext4Errors(Ext4ErrorCountIndicator),
    Ext4Writes(Ext4LifetimeWritesIndicator),
}

impl FilesystemPropertyIndicator<'_> {
    fn glyph(&self) -> Phosphor {
        match self {
            FilesystemPropertyIndicator::Mount(_) => Phosphor::HardDrive(Weight::Regular),
            FilesystemPropertyIndicator::Volume(_) => Phosphor::IdentificationCard(Weight::Regular),
            FilesystemPropertyIndicator::Inodes(_) => Phosphor::Files(Weight::Regular),
            FilesystemPropertyIndicator::MetadataRoom(_) => {
                Phosphor::TreeStructure(Weight::Regular)
            }
            FilesystemPropertyIndicator::Compression(_) => {
                Phosphor::ArrowsInSimple(Weight::Regular)
            }
            FilesystemPropertyIndicator::Ext4Errors(_) => Phosphor::WarningCircle(Weight::Regular),
            FilesystemPropertyIndicator::Ext4Writes(_) => Phosphor::PencilSimple(Weight::Regular),
        }
    }

    fn value_view<'node, Message: 'node>(&self, config: &Config) -> Element<'node, Message> {
        let locale = config.calendar.locale;
        let label = |text: String| -> Element<'node, Message> {
            panel_text(&config.theme.font, text).into()
        };
        match self {
            FilesystemPropertyIndicator::Mount(row) => label(row.label()),
            FilesystemPropertyIndicator::Volume(row) => label(row.label()),
            FilesystemPropertyIndicator::Inodes(row) => row![
                Element::from(Gauge::new(
                    row.fill(),
                    StatusLook::default(),
                    config.theme.font.icon_size_px,
                    config.theme.line_widths.fill_gauges,
                )),
                label(row.label(locale))
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            FilesystemPropertyIndicator::MetadataRoom(row) => label(row.label(locale)),
            FilesystemPropertyIndicator::Compression(row) => label(row.label(locale)),
            FilesystemPropertyIndicator::Ext4Errors(row) => badged(
                config,
                label(row.label(locale)),
                row.badge(),
                StatusLook {
                    severity: row.severity(),
                    ..StatusLook::default()
                },
            ),
            FilesystemPropertyIndicator::Ext4Writes(row) => label(row.label(locale)),
        }
    }

    fn status_look(&self) -> StatusLook {
        let severity = match self {
            FilesystemPropertyIndicator::Inodes(row) => row.severity(),
            FilesystemPropertyIndicator::MetadataRoom(row) => row.severity(),
            FilesystemPropertyIndicator::Ext4Errors(row) => row.severity(),
            FilesystemPropertyIndicator::Mount(_)
            | FilesystemPropertyIndicator::Volume(_)
            | FilesystemPropertyIndicator::Compression(_)
            | FilesystemPropertyIndicator::Ext4Writes(_) => Severity::Normal,
        };
        StatusLook {
            severity,
            ..StatusLook::default()
        }
    }
}

impl From<&FilesystemPropertyIndicator<'_>> for SectionBody {
    fn from(filesystem_property_indicator: &FilesystemPropertyIndicator<'_>) -> Self {
        match filesystem_property_indicator {
            FilesystemPropertyIndicator::Mount(row) => SectionBody::from(row),
            FilesystemPropertyIndicator::Volume(row) => SectionBody::from(row),
            FilesystemPropertyIndicator::Inodes(row) => SectionBody::from(row),
            FilesystemPropertyIndicator::MetadataRoom(row) => SectionBody::from(row),
            FilesystemPropertyIndicator::Compression(row) => SectionBody::from(row),
            FilesystemPropertyIndicator::Ext4Errors(row) => SectionBody::from(row),
            FilesystemPropertyIndicator::Ext4Writes(row) => SectionBody::from(row),
        }
    }
}

pub enum MountedPropertyState {
    Silent(IndicatorState),
    Toasting(ToastingState),
}

pub struct MountedProperty {
    pub property: FilesystemProperty,
    pub state: MountedPropertyState,
}

impl MountedProperty {
    #[must_use]
    pub fn indicator_state(&self) -> &IndicatorState {
        match &self.state {
            MountedPropertyState::Silent(indicator) => indicator,
            MountedPropertyState::Toasting(toasting) => &toasting.indicator,
        }
    }

    #[must_use]
    pub fn toasting_state(&self) -> Option<&ToastingState> {
        match &self.state {
            MountedPropertyState::Silent(_) => None,
            MountedPropertyState::Toasting(toasting) => Some(toasting),
        }
    }

    #[must_use]
    pub fn liveness(&self, group: &GroupState) -> Liveness {
        match &self.state {
            MountedPropertyState::Silent(indicator) => indicator.liveness(group),
            MountedPropertyState::Toasting(toasting) => toasting.liveness(group),
        }
    }

    pub fn presence(&self, usage: &LatestSourceValue<FilesystemUsageSource>) -> Presence {
        match usage.get().and_then(|usage| self.property.row(usage)) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn receive_usage(
        &mut self,
        usage: &FilesystemUsage,
        config: &Config,
        clock: Clock,
        group: &GroupState,
    ) -> NodeAction<NodeStateMessage> {
        let locale = config.calendar.locale;
        let Some(property_row) = self.property.row(usage) else {
            return NodeAction::None;
        };
        let name = self.name();
        match &mut self.state {
            MountedPropertyState::Toasting(toasting) => {
                let alert = match property_row {
                    FilesystemPropertyIndicator::Inodes(row) => row.alert(locale),
                    FilesystemPropertyIndicator::MetadataRoom(row) => row.alert(locale),
                    FilesystemPropertyIndicator::Ext4Errors(_)
                    | FilesystemPropertyIndicator::Mount(_)
                    | FilesystemPropertyIndicator::Volume(_)
                    | FilesystemPropertyIndicator::Compression(_)
                    | FilesystemPropertyIndicator::Ext4Writes(_) => return NodeAction::None,
                };
                toasting.raised(&alert, &name, config, clock, group)
            }
            MountedPropertyState::Silent(indicator) => {
                indicator.observed(property_row.status_look().severity, config, clock)
            }
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        usage: &LatestSourceValue<FilesystemUsageSource>,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        match usage.get().and_then(|usage| self.property.row(usage)) {
            Some(property_row) => IconGlyph::from(property_row.glyph()).view(
                config.theme.font.icon_size_px,
                self.indicator_state()
                    .recovery
                    .shown_look(property_row.status_look(), clock)
                    .glyph_color(),
            ),
            None => Space::new().into(),
        }
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        usage: &'node LatestSourceValue<FilesystemUsageSource>,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(usage)
            .unlisted_while_missing()
            .view(config, |usage| match self.property.row(usage) {
                Some(property_row) => property_row.value_view(config),
                None => Space::new().into(),
            })
    }
}

impl PanelNode for MountedProperty {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent LatestSourceValue<FilesystemUsageSource>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent, clock))
                    .value(self.value_view(config, from_parent))
                    .toggles(match &self.state {
                        MountedPropertyState::Silent(indicator) => indicator.toggles(config),
                        MountedPropertyState::Toasting(toasting) => {
                            toasting.toggles(config, parent_state)
                        }
                    }),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent, clock))
                .value(self.value_view(config, from_parent))
                .view(self.indicator_state(), parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, from_parent),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        match &mut self.state {
            MountedPropertyState::Silent(indicator) => indicator.update(message, parent_state),
            MountedPropertyState::Toasting(toasting) => toasting.update(message, parent_state),
        }
    }
}

impl CardedNode for MountedProperty {
    fn name(&self) -> NodeName {
        NodeName::fixed(self.property.title())
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let usage = from_parent;
        let sections = [usage.section(|usage| match self.property.row(usage) {
            Some(property_row) => SectionBody::from(&property_row),
            None => SectionBody {
                caption: Caption::Uncaptioned,
                content: SectionContent::Paragraph("this filesystem has no such property".into()),
            },
        })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
