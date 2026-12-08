use chrono::Locale;
use sottomano_surfaces::{
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::disk_storage::ext4_sysfs_counters::RecordedErrors;
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::indicator_drawing::ReadoutBadge;

const ERROR_MOMENT_FORMAT: &str = "%Y-%m-%d %H:%M UTC";

pub(super) struct Ext4ErrorCountIndicator {
    pub recorded_errors: RecordedErrors,
}

impl Ext4ErrorCountIndicator {
    pub(super) fn severity(&self) -> Severity {
        match self.recorded_errors {
            RecordedErrors::Clean => Severity::Normal,
            RecordedErrors::Recorded { .. } => Severity::Warning,
        }
    }

    pub(super) fn badge(&self) -> ReadoutBadge {
        match self.recorded_errors {
            RecordedErrors::Clean => ReadoutBadge::Unbadged,
            RecordedErrors::Recorded { count, .. } => ReadoutBadge::Counted(
                usize::try_from(count)
                    .expect("usize holds every u64 on the 64-bit targets we build"),
            ),
        }
    }

    pub(super) fn label(&self, locale: Locale) -> String {
        match self.recorded_errors {
            RecordedErrors::Clean => "none".to_owned(),
            RecordedErrors::Recorded { count, .. } => Quantity::count(count).localized_text(locale),
        }
    }
}

impl From<&Ext4ErrorCountIndicator> for Section {
    fn from(ext4_error_count_indicator: &Ext4ErrorCountIndicator) -> Self {
        match ext4_error_count_indicator.recorded_errors {
            RecordedErrors::Clean => Section::new(dictionary_table([LabeledValue::new(
                "Recorded errors",
                "none",
            )]))
            .titled("History"),
            RecordedErrors::Recorded {
                count,
                first_seen,
                last_seen,
            } => Section::new(dictionary_table([
                LabeledValue::new("Recorded errors", Quantity::count(count))
                    .level(Severity::Warning),
                LabeledValue::new(
                    "First seen",
                    first_seen.format(ERROR_MOMENT_FORMAT).to_string(),
                ),
                LabeledValue::new(
                    "Last seen",
                    last_seen.format(ERROR_MOMENT_FORMAT).to_string(),
                ),
            ]))
            .titled("History"),
        }
    }
}
