use std::{convert::Infallible, ops::Index};

use iced::{
    Alignment, Element,
    widget::{Space, row},
};
use sottomano_panel_nodes::group_indicators::{
    gauge::Gauge, indicator_drawing::badged, node_tree::panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::hover_card_body::{Caption, SectionBody, SectionContent},
    shell_theme::{status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    disk_storage::mounted_filesystem_usage::{Filesystem, FilesystemUsage, FilesystemUsageSource},
};
use sottomano_toml_config::{Config, severity::Severity};

use self::{
    compression_setting::CompressionSettingIndicator, ext4_error_count::Ext4ErrorCountIndicator,
    ext4_lifetime_writes::Ext4LifetimeWritesIndicator, inode_usage::InodeUsageIndicator,
    metadata_room::MetadataRoomIndicator, mount_access::MountAccessIndicator,
    volume_identity::VolumeIdentityIndicator,
};

mod compression_setting;
mod ext4_error_count;
mod ext4_lifetime_writes;
mod inode_usage;
mod metadata_room;
mod mount_access;
mod volume_identity;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
};

use corredo::popovers::ControlledValue;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeStateMessage, NodeValue, Presence,
    SectionNode,
};

use super::mounted_filesystem_group::{FilesystemCard, FilesystemInput};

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

impl Display for FilesystemProperty {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            FilesystemProperty::Mount => "Mount",
            FilesystemProperty::Volume => "Volume",
            FilesystemProperty::Inodes => "Inodes",
            FilesystemProperty::MetadataRoom => "Metadata room",
            FilesystemProperty::Compression => "Compression",
            FilesystemProperty::Ext4Errors => "Recorded errors",
            FilesystemProperty::Ext4Writes => "Writes",
        })
    }
}

impl FilesystemProperty {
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

pub struct MountedProperty {
    pub state: ChildState,
    pub property: FilesystemProperty,
    pub sections: BTreeMap<MountedPropertySection, SectionNode<MountedProperty>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MountedPropertySection {
    Property,
}

impl From<FilesystemProperty> for MountedProperty {
    fn from(property: FilesystemProperty) -> Self {
        Self {
            state: ChildState::default(),
            property,
            sections: BTreeMap::from([(
                MountedPropertySection::Property,
                SectionNode::<MountedProperty>::listed(
                    FilesystemUsageSource::NAME,
                    |node, input, _config, _clock| {
                        input.usage.section(|usage| match node.property.row(usage) {
                            Some(property_row) => SectionBody::from(&property_row),
                            None => SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(
                                    "this filesystem has no such property".into(),
                                ),
                            },
                        })
                    },
                ),
            )]),
        }
    }
}

impl Display for MountedProperty {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.property.fmt(formatter)
    }
}

impl Index<MountedPropertySection> for MountedProperty {
    type Output = SectionNode<MountedProperty>;

    fn index(&self, section: MountedPropertySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for MountedProperty {
    type ChildKey = MountedPropertySection;
    type Child = SectionNode<MountedProperty>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = FilesystemInput<'parent>;
    type Message = NodeStateMessage;

    fn child_keys(&self) -> impl Iterator<Item = MountedPropertySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<FilesystemCard> for MountedProperty {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: FilesystemInput<'_>, _clock: Clock) -> Presence {
        match input.usage.get().and_then(|usage| self.property.row(usage)) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn icon<'node>(
        &'node self,
        input: FilesystemInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, NodeStateMessage> {
        match input.usage.get().and_then(|usage| self.property.row(usage)) {
            Some(property_row) => IconGlyph::from(property_row.glyph()).view(
                config.theme.font.icon_size_px,
                self.state
                    .indicator()
                    .recovery
                    .shown_look(property_row.status_look(), clock)
                    .glyph_color(),
            ),
            None => Space::new().into(),
        }
    }

    fn value<'node>(
        &'node self,
        input: FilesystemInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, NodeStateMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.usage).unlisted_while_missing().view(
            config,
            |usage| match self.property.row(usage) {
                Some(property_row) => property_row.value_view(config),
                None => Space::new().into(),
            },
        ))
    }

    fn reading_changed(
        &mut self,
        input: FilesystemInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<NodeStateMessage>> {
        let Some(property_row) = input.usage.get().and_then(|usage| self.property.row(usage))
        else {
            return NodeAction::None;
        };
        let locale = config.calendar.locale;
        let alert = match &property_row {
            FilesystemPropertyIndicator::Inodes(row) => row.alert(locale),
            FilesystemPropertyIndicator::MetadataRoom(row) => row.alert(locale),
            FilesystemPropertyIndicator::Ext4Errors(_)
            | FilesystemPropertyIndicator::Mount(_)
            | FilesystemPropertyIndicator::Volume(_)
            | FilesystemPropertyIndicator::Compression(_)
            | FilesystemPropertyIndicator::Ext4Writes(_) => {
                return self.state.indicator_mut().observed(
                    property_row.status_look().severity,
                    config,
                    clock,
                );
            }
        };
        self.state
            .raised(alert, self.to_string(), config, clock, input.group_state)
    }
}
