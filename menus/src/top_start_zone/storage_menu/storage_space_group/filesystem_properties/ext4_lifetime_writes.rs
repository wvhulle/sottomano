use chrono::Locale;
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::disk_storage::ext4_sysfs_counters::Ext4Counters;

pub(super) struct Ext4LifetimeWritesIndicator {
    pub counters: Ext4Counters,
}

impl Ext4LifetimeWritesIndicator {
    pub(super) fn label(&self, locale: Locale) -> String {
        Quantity::size(self.counters.lifetime_written).localized_text(locale)
    }
}

impl From<&Ext4LifetimeWritesIndicator> for Section {
    fn from(ext4_lifetime_writes_indicator: &Ext4LifetimeWritesIndicator) -> Self {
        Section::new(dictionary_table([
            LabeledValue::new(
                "Written over lifetime",
                Quantity::size(ext4_lifetime_writes_indicator.counters.lifetime_written),
            ),
            LabeledValue::new(
                "Written since mount",
                Quantity::size(ext4_lifetime_writes_indicator.counters.written_since_mount),
            ),
        ]))
        .titled("Totals")
    }
}
