use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::{AllowedDeviceData, BcachefsDeviceSpace},
    block_filesystem_mounts::KernelDevice,
    whole_disk_space_occupancy::DiskSpaceOccupancy,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{DriveInteraction, DriveSource, PhysicalDiskSamples, PhysicalDriveGroup};
use crate::{
    group_indicators::{
        gauge::percent_fill,
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::storage_menu::physical_drive_group::DriveMessage,
};

const WRITABLE_MEMBER_STATE: &str = "rw";

pub(super) struct BcachefsMemberIndicator<'view> {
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

impl BcachefsMemberIndicator<'_> {
    pub(super) fn hover_card(&self) -> Vec<Section> {
        let metadata_text = match self.device.allowed_data {
            AllowedDeviceData::DataAndMetadata => "data and metadata",
            AllowedDeviceData::DataOnly => "data only",
        };
        vec![Section::new(
            "Device",
            dictionary_table([
                LabeledValue::new("Device label", self.device.label.clone()),
                LabeledValue::new("Partition", self.device.partition.clone()),
                LabeledValue::new("State", self.device.state.clone())
                    .level(self.writable_severity()),
                LabeledValue::new("Used", Quantity::share(percent_fill(self.used_percent()))),
                LabeledValue::new("Free", Quantity::size(self.device.free)),
                LabeledValue::new("Capacity", Quantity::size(self.device.capacity)),
                LabeledValue::new("Holds", metadata_text),
            ]),
        )]
    }
}

pub struct BcachefsMember<'model> {
    pub disk: &'model KernelDevice,
    pub samples: &'model PhysicalDiskSamples,
    pub device: &'model BcachefsDeviceSpace,
}

impl<'model> PanelNode<'model> for BcachefsMember<'model> {
    type Message = DriveMessage;
    type Interaction = DriveInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::Named(self.device.partition.clone().into())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::HardDrives(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.samples.space.hover_card_with(
            BcachefsMemberIndicator {
                device: self.device,
            }
            .hover_card(),
        )
    }
}

impl<'model> Indicator<'model> for BcachefsMember<'model> {
    type Reading = DiskSpaceOccupancy;

    fn reading(&self) -> Held<'model, DiskSpaceOccupancy> {
        Held::from(&self.samples.space)
    }

    fn readout(
        &self,
        _occupancy: &'model DiskSpaceOccupancy,
        config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{} free",
                Quantity::size(self.device.free).localized_text(config.calendar.locale)
            )),
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _occupancy: &'model DiskSpaceOccupancy,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            self.device.partition.clone(),
            BcachefsMemberIndicator {
                device: self.device,
            }
            .writable_severity(),
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<DriveMessage, DriveInteraction> {
        Refresh::Interaction(DriveInteraction::Refresh(DriveSource::Space(
            self.disk.name.clone(),
        )))
    }
}

impl PhysicalDriveGroup {
    pub(super) fn bcachefs_members<'model>(
        disk: &'model KernelDevice,
        samples: &'model PhysicalDiskSamples,
    ) -> Vec<BcachefsMember<'model>> {
        samples
            .space
            .get()
            .into_iter()
            .flat_map(|occupancy| &occupancy.filesystem_shares)
            .flat_map(|share| &share.bcachefs_members)
            .map(|device| BcachefsMember {
                disk,
                samples,
                device,
            })
            .collect()
    }
}
