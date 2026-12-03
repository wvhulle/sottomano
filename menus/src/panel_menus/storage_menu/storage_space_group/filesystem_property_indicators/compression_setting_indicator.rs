use bytesize::ByteSize;
use chrono::Locale;
use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::{Quantity, localized_decimal},
    shell_theme::indicator_state::{Activity, IndicatorState},
};
use sottomano_system_readings::disk_storage::{
    bcachefs_filesystem_space::BcachefsSpace,
    block_filesystem_mounts::mount_compression_options::Compression,
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::{
    group_indicator::{GroupIndicator, PanelVisibility},
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

const BCACHEFS_NO_COMPRESSION: &str = "none";

pub(super) enum CompressionSettingIndicator<'view> {
    Btrfs(&'view Compression),
    Bcachefs(&'view BcachefsSpace),
}

impl CompressionSettingIndicator<'_> {
    pub(super) fn is_enabled(&self) -> bool {
        match self {
            CompressionSettingIndicator::Btrfs(compression) => {
                **compression != Compression::Disabled
            }
            CompressionSettingIndicator::Bcachefs(space) => {
                space.compression != BCACHEFS_NO_COMPRESSION
                    || space.background_compression != BCACHEFS_NO_COMPRESSION
            }
        }
    }

    fn algorithm_text(&self) -> String {
        match self {
            CompressionSettingIndicator::Btrfs(compression) => compression.to_string(),
            CompressionSettingIndicator::Bcachefs(space)
                if space.background_compression == space.compression
                    || space.background_compression == BCACHEFS_NO_COMPRESSION =>
            {
                space.compression.clone()
            }
            CompressionSettingIndicator::Bcachefs(space) => format!(
                "{}, {} in background",
                space.compression, space.background_compression
            ),
        }
    }
}

fn compression_ratio(space: &BcachefsSpace) -> Option<f64> {
    let extents = space.compressed_extents;
    (extents.compressed > ByteSize::default())
        .then(|| extents.uncompressed.as_u64() as f64 / extents.compressed.as_u64() as f64)
}

impl<'view> CompressionSettingIndicator<'view> {
    pub(super) fn indicator(self, locale: Locale) -> GroupIndicator<'view> {
        let ratio = match self {
            CompressionSettingIndicator::Bcachefs(space) => compression_ratio(space),
            CompressionSettingIndicator::Btrfs(_) => None,
        };
        let label = match ratio {
            Some(ratio) => format!(
                "{}  {}×",
                self.algorithm_text(),
                localized_decimal(ratio, 1, locale)
            ),
            None => self.algorithm_text(),
        };
        GroupIndicator::glyph_only(
            "Compression",
            Phosphor::ArrowsInSimple(Weight::Regular).into(),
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
        let compressed_sizes = match self {
            CompressionSettingIndicator::Bcachefs(space)
                if space.compressed_extents.compressed > ByteSize::default() =>
            {
                vec![
                    LabeledValue::new(
                        "Before compression",
                        Quantity::size(space.compressed_extents.uncompressed),
                    ),
                    LabeledValue::new(
                        "After compression",
                        Quantity::size(space.compressed_extents.compressed),
                    ),
                ]
            }
            CompressionSettingIndicator::Bcachefs(_) | CompressionSettingIndicator::Btrfs(_) => {
                Vec::new()
            }
        };
        vec![Section::new(
            "Setting",
            dictionary_table(
                [LabeledValue::new("Compression", self.algorithm_text())]
                    .into_iter()
                    .chain(compressed_sizes),
            ),
        )]
    }
}
