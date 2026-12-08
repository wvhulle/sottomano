use chrono::Locale;
use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge,
    indicator_alert::NodeAlert,
    indicator_drawing::badged,
    node_tree::{
        AlertDeclaration, CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{
        Caption, SectionBody, SectionContent,
        hover_card_source_delivery::{AlertWatch, HoverCard},
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        menu_row_metrics::menu_metrics, status_look::StatusLook, themed_text::panel_text,
    },
};
use sottomano_system_readings::disk_storage::mounted_filesystem_usage::{
    Filesystem, FilesystemUsage,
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
use super::mounted_filesystem_group::FilesystemReadings;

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
    pub fn watched_by_default(self) -> AlertWatch {
        match self {
            FilesystemProperty::Inodes | FilesystemProperty::MetadataRoom => AlertWatch::Watched,
            FilesystemProperty::Mount
            | FilesystemProperty::Volume
            | FilesystemProperty::Compression
            | FilesystemProperty::Ext4Errors
            | FilesystemProperty::Ext4Writes => AlertWatch::Unwatched,
        }
    }

    #[must_use]
    pub fn alerting(self) -> AlertDeclaration {
        match self {
            FilesystemProperty::Inodes
            | FilesystemProperty::MetadataRoom
            | FilesystemProperty::Ext4Errors => AlertDeclaration::Declared,
            FilesystemProperty::Mount
            | FilesystemProperty::Volume
            | FilesystemProperty::Compression
            | FilesystemProperty::Ext4Writes => AlertDeclaration::Undeclared,
        }
    }

    fn row<'view>(
        &self,
        usage: &'view FilesystemUsage,
    ) -> Option<FilesystemPropertyIndicator<'view>> {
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

    fn alert<Message>(&self, locale: Locale) -> Option<NodeAlert<Message>> {
        match self {
            FilesystemPropertyIndicator::Inodes(row) => Some(row.alert(locale)),
            FilesystemPropertyIndicator::MetadataRoom(row) => Some(row.alert(locale)),
            FilesystemPropertyIndicator::Ext4Errors(row) => Some(NodeAlert::from(row.severity())),
            FilesystemPropertyIndicator::Mount(_)
            | FilesystemPropertyIndicator::Volume(_)
            | FilesystemPropertyIndicator::Compression(_)
            | FilesystemPropertyIndicator::Ext4Writes(_) => None,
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

pub struct MountedProperty {
    pub property: FilesystemProperty,
    pub state: IndicatorState,
}

impl MountedProperty {
    pub fn presence(&self, readings: &FilesystemReadings) -> Presence {
        match readings
            .usage
            .get()
            .and_then(|usage| self.property.row(usage))
        {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    pub fn property_alert<Message>(
        &self,
        usage: &FilesystemUsage,
        config: &Config,
    ) -> Option<NodeAlert<Message>> {
        self.property
            .row(usage)
            .and_then(|property_row| property_row.alert(config.calendar.locale))
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        readings: &FilesystemReadings,
    ) -> Element<'node, NodeStateMessage> {
        match readings
            .usage
            .get()
            .and_then(|usage| self.property.row(usage))
        {
            Some(property_row) => IconGlyph::from(property_row.glyph()).view(
                config.theme.font.icon_size_px,
                property_row.status_look().glyph_color(),
            ),
            None => Space::new().into(),
        }
    }

    fn value_view<'node>(
        &self,
        config: &'node Config,
        readings: &'node FilesystemReadings,
    ) -> Element<'node, NodeStateMessage> {
        NodeValue::from(&readings.usage)
            .unlisted_while_missing()
            .view(config, |usage| match self.property.row(usage) {
                Some(property_row) => property_row.value_view(config),
                None => Space::new().into(),
            })
    }
}

impl PanelNode for MountedProperty {
    type Message = NodeStateMessage;
    type FromParent<'parent> = &'parent FilesystemReadings;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, from_parent))
                    .value(self.value_view(config, from_parent))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, from_parent))
                .value(self.value_view(config, from_parent))
                .view(&self.state, parent_state, config),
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
        self.state.update(message, parent_state)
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
        let readings = from_parent;
        let sections = [readings
            .usage
            .section(|usage| match self.property.row(usage) {
                Some(property_row) => SectionBody::from(&property_row),
                None => SectionBody {
                    caption: Caption::Uncaptioned,
                    content: SectionContent::Paragraph(
                        "this filesystem has no such property".into(),
                    ),
                },
            })];
        self.gestures(config, from_parent).hover_card(sections)
    }
}
