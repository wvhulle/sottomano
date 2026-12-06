use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::disk_storage::{
    mounted_filesystem_usage::FilesystemUsage, udev_volume_identity::VolumePropertyKind,
};

use crate::group_indicators::indicator_drawing::{
    IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel,
};

pub(super) struct VolumeIdentityIndicator<'view> {
    pub usage: &'view FilesystemUsage,
}

fn property_title(kind: VolumePropertyKind) -> &'static str {
    match kind {
        VolumePropertyKind::Version => "On-disk format",
        VolumePropertyKind::Label => "Label",
        VolumePropertyKind::Uuid => "UUID",
    }
}

impl VolumeIdentityIndicator<'_> {
    pub(super) fn readout(&self) -> IndicatorReadout {
        let volume = &self.usage.volume;
        let fs_type = &self.usage.mount.fs_type;
        let format_text = match volume.property_value(VolumePropertyKind::Version) {
            Some(version) if version.starts_with(|first: char| first.is_ascii_digit()) => {
                format!("{fs_type} {version}")
            }
            Some(named_version) => named_version.to_owned(),
            None => fs_type.clone(),
        };
        let label = match volume.property_value(VolumePropertyKind::Label) {
            Some(volume_label) => format!("{format_text}  “{volume_label}”"),
            None => format_text,
        };
        IndicatorReadout {
            label: ReadoutLabel::Labeled(label),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Identity",
            dictionary_table(
                [LabeledValue::new(
                    "Filesystem",
                    self.usage.mount.fs_type.clone(),
                )]
                .into_iter()
                .chain(self.usage.volume.properties.iter().map(|property| {
                    LabeledValue::new(property_title(property.kind), property.value.clone())
                }))
                .chain([LabeledValue::new(
                    "Block size",
                    Quantity::size(self.usage.block_size),
                )]),
            ),
        )]
    }
}
