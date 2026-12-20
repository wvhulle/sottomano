use chrono::Locale;
use protection_status_proxy::ScanProgress;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    localized_text::localized_quantities::Quantity,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_toml_config::severity::Severity;

use super::protection_reading_row::ProtectionReading;

impl ProtectionReading for ScanProgress {
    const GLYPH: Phosphor = Phosphor::FileMagnifyingGlass(Weight::Regular);

    fn reading_look(&self, _clock: Clock) -> StatusLook {
        match self {
            ScanProgress::Idle | ScanProgress::Unrecognised => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            ScanProgress::ManualPreparing | ScanProgress::ManualFindingFiles { .. } => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            ScanProgress::ManualScanning { threat_count, .. } if *threat_count > 0 => StatusLook {
                severity: Severity::Critical,
                ..StatusLook::default()
            },
            ScanProgress::ManualScanning { .. } | ScanProgress::ScheduledRunning => {
                StatusLook::default()
            }
        }
    }

    fn reading_text(&self, _clock: Clock, _locale: Locale) -> String {
        match self {
            ScanProgress::Idle => "idle".to_owned(),
            ScanProgress::ManualPreparing => "preparing".to_owned(),
            ScanProgress::ManualFindingFiles { found_file_count } => {
                format!("finding files: {found_file_count}")
            }
            ScanProgress::ManualScanning {
                inspected_file_count,
                planned_file_count,
                ..
            } => format!("{inspected_file_count}/{planned_file_count}"),
            ScanProgress::ScheduledRunning => "scheduled scan".to_owned(),
            ScanProgress::Unrecognised => "unrecognised".to_owned(),
        }
    }

    fn reading_section(&self) -> SectionBody {
        let entries = match self {
            ScanProgress::Idle => vec![LabeledValue::new("Scan", "none running")],
            ScanProgress::ManualPreparing => vec![LabeledValue::new("Manual scan", "preparing")],
            ScanProgress::ManualFindingFiles { found_file_count } => vec![
                LabeledValue::new("Manual scan", "finding files"),
                LabeledValue::new("Found files", Quantity::count(*found_file_count)),
            ],
            ScanProgress::ManualScanning {
                inspected_file_count,
                planned_file_count,
                threat_count,
            } => vec![
                LabeledValue::new("Manual scan", "scanning"),
                LabeledValue::new("Inspected files", Quantity::count(*inspected_file_count)),
                LabeledValue::new("Planned files", Quantity::count(*planned_file_count)),
                LabeledValue::new("Threats", Quantity::count(*threat_count)).level(
                    if *threat_count > 0 {
                        Severity::Critical
                    } else {
                        Severity::Good
                    },
                ),
            ],
            ScanProgress::ScheduledRunning => vec![LabeledValue::new("Scheduled scan", "running")],
            ScanProgress::Unrecognised => vec![LabeledValue::new("Scan", "unrecognised")],
        };
        SectionBody::from(dictionary_table(entries))
    }
}
