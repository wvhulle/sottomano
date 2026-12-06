use chrono::Locale;
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::disk_storage::ext4_sysfs_counters::Ext4Counters;

use crate::group_indicators::indicator_drawing::{
    IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel,
};

pub(super) struct Ext4LifetimeWritesIndicator {
    pub counters: Ext4Counters,
}

impl Ext4LifetimeWritesIndicator {
    pub(super) fn readout(&self, locale: Locale) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(
                Quantity::size(self.counters.lifetime_written).localized_text(locale),
            ),
            gauge: ReadoutGauge::Ungauged,
            badge: ReadoutBadge::Unbadged,
        }
    }

    pub(super) fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Totals",
            dictionary_table([
                LabeledValue::new(
                    "Written over lifetime",
                    Quantity::size(self.counters.lifetime_written),
                ),
                LabeledValue::new(
                    "Written since mount",
                    Quantity::size(self.counters.written_since_mount),
                ),
            ]),
        )]
    }
}
