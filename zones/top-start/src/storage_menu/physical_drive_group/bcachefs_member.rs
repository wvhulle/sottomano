use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    gauge::percent_fill,
    node_tree::{
        ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, SectionNode,
        panel_node::PanelNode,
    },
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
    shell_theme::{status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    disk_storage::{
        bcachefs_filesystem_space::{AllowedDeviceData, BcachefsDeviceSpace},
        whole_disk_space_occupancy::{DiskSpaceOccupancy, DiskSpaceOccupancySource},
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::disk_drive_card::{DiskDriveCard, DriveIndicatorMessage, DriveInput};

const WRITABLE_MEMBER_STATE: &str = "rw";

struct BcachefsMemberIndicator<'view> {
    pub device: &'view BcachefsDeviceSpace,
}

impl BcachefsMemberIndicator<'_> {
    fn writable_severity(&self) -> Severity {
        if self.device.state == WRITABLE_MEMBER_STATE {
            Severity::Normal
        } else {
            Severity::Warning
        }
    }

    fn used_percent(&self) -> i64 {
        let capacity = self.device.capacity.as_u64();
        if capacity == 0 {
            return 0;
        }
        let used = capacity
            .checked_sub(self.device.free.as_u64())
            .expect("the source rejects members with more reusable than total buckets");
        (used as f64 * 100.0 / capacity as f64).round() as i64
    }
}

impl From<&BcachefsMemberIndicator<'_>> for SectionBody {
    fn from(bcachefs_member_indicator: &BcachefsMemberIndicator<'_>) -> Self {
        let metadata_text = match bcachefs_member_indicator.device.allowed_data {
            AllowedDeviceData::DataAndMetadata => "data and metadata",
            AllowedDeviceData::DataOnly => "data only",
        };
        SectionBody::from(dictionary_table([
            LabeledValue::new(
                "Device label",
                bcachefs_member_indicator.device.label.clone(),
            ),
            LabeledValue::new(
                "Partition",
                bcachefs_member_indicator.device.partition.clone(),
            ),
            LabeledValue::new("State", bcachefs_member_indicator.device.state.clone())
                .level(bcachefs_member_indicator.writable_severity()),
            LabeledValue::new(
                "Used",
                Quantity::share(percent_fill(bcachefs_member_indicator.used_percent())),
            ),
            LabeledValue::new(
                "Free",
                Quantity::size(bcachefs_member_indicator.device.free),
            ),
            LabeledValue::new(
                "Capacity",
                Quantity::size(bcachefs_member_indicator.device.capacity),
            ),
            LabeledValue::new("Holds", metadata_text),
        ]))
    }
}

pub fn member_devices(
    occupancy: &DiskSpaceOccupancy,
) -> impl Iterator<Item = &BcachefsDeviceSpace> {
    occupancy
        .filesystem_shares
        .iter()
        .flat_map(|share| &share.bcachefs_members)
}

pub struct BcachefsMember {
    pub state: ChildState,
    pub partition: String,
    pub sections: BTreeMap<BcachefsMemberSection, SectionNode<BcachefsMember>>,
}

impl BcachefsMember {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::HardDrives(Weight::Regular).into()
    }

    pub(crate) fn listed_sections() -> BTreeMap<BcachefsMemberSection, SectionNode<BcachefsMember>>
    {
        BTreeMap::from([(
            BcachefsMemberSection::Member,
            SectionNode::<BcachefsMember>::listed(
                DiskSpaceOccupancySource::NAME,
                |node, input, _config, _clock| {
                    input
                        .space
                        .section(|occupancy| match node.device(occupancy) {
                            Some(device) => SectionBody::from(&BcachefsMemberIndicator { device }),
                            None => SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(
                                    "the member is no longer listed".into(),
                                ),
                            },
                        })
                },
            ),
        )])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BcachefsMemberSection {
    Member,
}

impl BcachefsMember {
    #[must_use]
    pub fn new(partition: String) -> Self {
        Self {
            state: ChildState::default(),
            partition,
            sections: Self::listed_sections(),
        }
    }
}

impl Display for BcachefsMember {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.partition)
    }
}

impl BcachefsMember {
    fn device<'space>(
        &self,
        occupancy: &'space DiskSpaceOccupancy,
    ) -> Option<&'space BcachefsDeviceSpace> {
        member_devices(occupancy).find(|device| device.partition == self.partition)
    }

    fn severity(&self, input: DriveInput<'_>) -> Severity {
        match input
            .space
            .get()
            .and_then(|occupancy| self.device(occupancy))
        {
            Some(device) => BcachefsMemberIndicator { device }.writable_severity(),
            None => Severity::Normal,
        }
    }
}

impl Index<BcachefsMemberSection> for BcachefsMember {
    type Output = SectionNode<BcachefsMember>;

    fn index(&self, section: BcachefsMemberSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for BcachefsMember {
    type ChildKey = BcachefsMemberSection;
    type Child = SectionNode<BcachefsMember>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = DriveInput<'parent>;
    type Message = DriveIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = BcachefsMemberSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DiskDriveCard> for BcachefsMember {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn icon<'node>(
        &'node self,
        input: DriveInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, DriveIndicatorMessage> {
        let look = StatusLook {
            severity: self.severity(input),
            ..StatusLook::default()
        };
        let look = self.state.indicator().recovery.shown_look(look, clock);
        self.node_glyph()
            .view(config.theme.font.icon_size_px, look.glyph_color())
    }

    fn value<'node>(
        &'node self,
        input: DriveInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, DriveIndicatorMessage> {
        ControlledValue::Uncontrolled(NodeValue::from(input.space).view(config, |occupancy| {
            match self.device(occupancy) {
                Some(device) => panel_text(
                    &config.theme.font,
                    format!(
                        "{} free",
                        Quantity::size(device.free).localized_text(config.calendar.locale)
                    ),
                )
                .into(),
                None => Space::new().into(),
            }
        }))
    }

    fn reading_changed(
        &mut self,
        input: DriveInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<DriveIndicatorMessage>> {
        let severity = self.severity(input);
        self.state.indicator_mut().observed(severity, config, clock)
    }
}
