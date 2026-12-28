use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    gauge::{Gauge, percent_fill},
    node_tree::{ChildState, IndicatorNode, NodeValue, SectionNode, panel_node::PanelNode},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::{
    Source,
    disk_storage::whole_disk_space_occupancy::{
        DiskSpaceOccupancy, DiskSpaceOccupancySource, FilesystemShares,
    },
};
use sottomano_toml_config::Config;

use super::disk_drive_card::{DiskDriveCard, DriveIndicatorMessage, DriveInput};

fn disk_space_section(occupancy: &DiskSpaceOccupancy) -> SectionBody {
    SectionBody::from(dictionary_table([
        LabeledValue::new("Disk", occupancy.disk.as_str()),
        LabeledValue::new("Used", Quantity::share(percent_fill(occupancy.used_pct()))),
        LabeledValue::new("Free", Quantity::size(occupancy.free())),
        LabeledValue::new("Capacity", Quantity::size(occupancy.capacity)),
    ]))
}

fn filesystem_shares_section(shares: &FilesystemShares) -> SectionBody {
    if shares.shares.is_empty() {
        return SectionBody {
            caption: Caption::Uncaptioned,
            content: SectionContent::Paragraph("no mounted filesystems on this disk".into()),
        };
    }
    SectionBody::from(dictionary_table(shares.shares.iter().map(|share| {
        LabeledValue::new(
            format!("{} ({})", share.mount_point.display(), share.fs_type),
            Quantity::size(share.used_on_disk),
        )
    })))
}

pub struct DiskSpace {
    pub state: ChildState,
    pub sections: BTreeMap<DiskSpaceSection, SectionNode<DiskSpace>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiskSpaceSection {
    Occupancy,
    FilesystemShares,
}

impl Default for DiskSpace {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    DiskSpaceSection::Occupancy,
                    SectionNode::<DiskSpace>::listed(
                        DiskSpaceOccupancySource::NAME,
                        |_node, input, _config, _clock| input.space.section(disk_space_section),
                    ),
                ),
                (
                    DiskSpaceSection::FilesystemShares,
                    SectionNode::<DiskSpace>::listed(
                        "Used by filesystem",
                        |_node, input, _config, _clock| {
                            input.space.section(|occupancy| {
                                filesystem_shares_section(&FilesystemShares::from(occupancy))
                            })
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for DiskSpace {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(DiskSpaceOccupancySource::NAME)
    }
}

impl Index<DiskSpaceSection> for DiskSpace {
    type Output = SectionNode<DiskSpace>;

    fn index(&self, section: DiskSpaceSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DiskSpace {
    type ChildKey = DiskSpaceSection;
    type Child = SectionNode<DiskSpace>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = DriveInput<'parent>;
    type Message = DriveIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = DiskSpaceSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DiskDriveCard> for DiskSpace {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _input: DriveInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, DriveIndicatorMessage> {
        IconGlyph::from(Phosphor::HardDrive(Weight::Regular))
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        input: DriveInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, DriveIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.space).view(config, |occupancy| {
            Gauge::new(
                percent_fill(occupancy.used_pct()),
                StatusLook::default(),
                config.theme.font.icon_size_px,
                config.theme.line_widths.fill_gauges,
            )
            .into()
        }))
    }
}
