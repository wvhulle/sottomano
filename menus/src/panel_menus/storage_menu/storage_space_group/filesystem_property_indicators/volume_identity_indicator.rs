use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::disk_storage::{
    mounted_filesystem_usage::FilesystemUsage, udev_volume_identity::VolumePropertyKind,
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::{
    group_indicator::{GroupIndicator, PanelVisibility},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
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

impl<'view> VolumeIdentityIndicator<'view> {
    pub(super) fn indicator(self) -> GroupIndicator<'view> {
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
        GroupIndicator::glyph_only(
            "Volume",
            Phosphor::IdentificationCard(Weight::Regular).into(),
            IndicatorState {
                activity: Activity::On,
                severity: Severity::Normal,
            },
        )
        .with_readout(IndicatorReadout {
            label: ReadoutLabel::Labeled(label),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        })
        .with_panel_visibility(PanelVisibility::Hidden)
        .with_hover_card(Box::new(move |_| self.hover_card()))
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
