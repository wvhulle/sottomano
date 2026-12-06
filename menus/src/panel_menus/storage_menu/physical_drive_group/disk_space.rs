use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::{background_work::snapshot_subscription, clock::Clock},
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{
    SnapshotSource,
    disk_storage::{
        block_filesystem_mounts::KernelDevice, whole_disk_space_occupancy::DiskSpaceOccupancy,
    },
};
use sottomano_toml_config::Config;

use super::{DriveInteraction, DriveSource, PhysicalDiskSamples, PhysicalDriveGroup};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        indicator_drawing::{IdentityOrdinal, IndicatorReadout, NodeIcon, ReadoutGauge},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::storage_menu::physical_drive_group::DriveMessage,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskMarking {
    OnlyDisk,
    Numbered { ordinal: u8 },
}

pub(crate) fn disk_space_hover_card(occupancy: &DiskSpaceOccupancy) -> Vec<Section> {
    let summary = Section::new(
        "Usage",
        dictionary_table([
            LabeledValue::new("Disk", occupancy.disk.as_str()),
            LabeledValue::new("Used", Quantity::share(percent_fill(occupancy.used_pct()))),
            LabeledValue::new("Free", Quantity::size(occupancy.free())),
            LabeledValue::new("Capacity", Quantity::size(occupancy.capacity)),
        ]),
    );
    let filesystem_shares = Section::new(
        "Used by filesystem",
        dictionary_table(occupancy.filesystem_shares.iter().map(|share| {
            LabeledValue::new(
                format!("{} ({})", share.mount_point.display(), share.fs_type),
                Quantity::size(share.used_on_disk),
            )
        })),
    );
    vec![summary, filesystem_shares]
}

impl PhysicalDriveGroup {
    pub(super) fn disk_marking(&self, disk: &KernelDevice) -> DiskMarking {
        if self.disks.len() < 2 {
            return DiskMarking::OnlyDisk;
        }
        self.disks
            .keys()
            .position(|known| known == disk)
            .map(|position| u8::try_from(position + 1).expect("fewer than 255 disks are attached"))
            .map_or(DiskMarking::OnlyDisk, |ordinal| DiskMarking::Numbered {
                ordinal,
            })
    }
}

pub struct DiskSpace<'model> {
    pub drives: &'model PhysicalDriveGroup,
    pub disk: &'model KernelDevice,
    pub samples: &'model PhysicalDiskSamples,
}

impl<'model> PanelNode<'model> for DiskSpace<'model> {
    type Message = DriveMessage;
    type Interaction = DriveInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(DiskSpaceOccupancy::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::HardDrive(Weight::Regular).into())
    }

    fn source(&self, _config: &Config) -> Subscription<DriveMessage> {
        snapshot_subscription::<DiskSpaceOccupancy>(self.drives.occupancy_inputs(self.disk))
            .with(self.disk.clone())
            .map(|(disk, sample)| DriveMessage::DiskSpace(disk, Box::new(sample)))
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.samples
            .space
            .sections_described_by(disk_space_hover_card)
    }
}

impl<'model> Indicator<'model> for DiskSpace<'model> {
    type Reading = DiskSpaceOccupancy;

    fn reading(&self) -> Held<'model, DiskSpaceOccupancy> {
        Held::from(&self.samples.space)
    }

    fn readout(
        &self,
        occupancy: &'model DiskSpaceOccupancy,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        let fill = percent_fill(occupancy.used_pct());
        IndicatorReadout {
            gauge: ReadoutGauge::Gauged { fill, live: fill },
            ..IndicatorReadout::default()
        }
    }

    fn ordinal(&self) -> IdentityOrdinal {
        match self.drives.disk_marking(self.disk) {
            DiskMarking::OnlyDisk => IdentityOrdinal::Unnumbered,
            DiskMarking::Numbered { ordinal } => IdentityOrdinal::Numbered(ordinal),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<DriveMessage, DriveInteraction> {
        Refresh::Interaction(DriveInteraction::Refresh(DriveSource::Space(
            self.disk.name.clone(),
        )))
    }
}
