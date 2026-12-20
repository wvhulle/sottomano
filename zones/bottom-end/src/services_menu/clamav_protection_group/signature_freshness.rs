use chrono::Locale;
use protection_status_proxy::{DatabaseAge, SignatureFreshness, UpdaterState};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{
        localized_durations::relative_moment_text, localized_time::LocalizedTimeFormat,
    },
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_toml_config::severity::Severity;

use super::protection_reading_row::{ProtectionReading, UnixMoment};

fn database_age_text(database_age: DatabaseAge) -> &'static str {
    match database_age {
        DatabaseAge::Fresh { .. } => "fresh",
        DatabaseAge::Aging { .. } => "aging",
        DatabaseAge::Stale { .. } => "stale",
        DatabaseAge::Missing => "missing",
        DatabaseAge::Undetermined => "undetermined",
        DatabaseAge::Unrecognised => "unrecognised",
    }
}

fn database_age_severity(database_age: DatabaseAge) -> Severity {
    match database_age {
        DatabaseAge::Fresh { .. } => Severity::Good,
        DatabaseAge::Aging { .. } => Severity::Warning,
        DatabaseAge::Stale { .. } | DatabaseAge::Missing => Severity::Critical,
        DatabaseAge::Undetermined | DatabaseAge::Unrecognised => Severity::Normal,
    }
}

fn database_built_at(database_age: DatabaseAge) -> Option<UnixMoment> {
    match database_age {
        DatabaseAge::Fresh {
            built_at_unix_seconds,
        }
        | DatabaseAge::Aging {
            built_at_unix_seconds,
        }
        | DatabaseAge::Stale {
            built_at_unix_seconds,
        } => Some(UnixMoment::from(built_at_unix_seconds)),
        DatabaseAge::Missing | DatabaseAge::Undetermined | DatabaseAge::Unrecognised => None,
    }
}

fn updater_text(updater_state: UpdaterState) -> &'static str {
    match updater_state {
        UpdaterState::Healthy => "updating",
        UpdaterState::Failing => "failing",
        UpdaterState::NotSetUp => "not set up",
        UpdaterState::Unrecognised => "unrecognised",
    }
}

fn updater_severity(updater_state: UpdaterState) -> Severity {
    match updater_state {
        UpdaterState::Healthy => Severity::Good,
        UpdaterState::Failing | UpdaterState::NotSetUp => Severity::Warning,
        UpdaterState::Unrecognised => Severity::Normal,
    }
}

impl ProtectionReading for SignatureFreshness {
    const GLYPH: Phosphor = Phosphor::Database(Weight::Regular);

    fn reading_look(&self, _clock: Clock) -> StatusLook {
        match self {
            SignatureFreshness::NotGatheredYet => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            SignatureFreshness::Checked {
                database_age,
                updater_state,
            } => StatusLook {
                severity: database_age_severity(*database_age)
                    .max(updater_severity(*updater_state)),
                ..StatusLook::default()
            },
            SignatureFreshness::Unrecognised => StatusLook::default(),
        }
    }

    fn reading_text(&self, clock: Clock, locale: Locale) -> String {
        match self {
            SignatureFreshness::NotGatheredYet => "checking".to_owned(),
            SignatureFreshness::Checked { database_age, .. } => {
                match database_built_at(*database_age) {
                    Some(UnixMoment::Dated(built_at)) => {
                        relative_moment_text(built_at, clock.utc(), locale)
                    }
                    Some(UnixMoment::OutOfRange) | None => {
                        database_age_text(*database_age).to_owned()
                    }
                }
            }
            SignatureFreshness::Unrecognised => "unrecognised".to_owned(),
        }
    }

    fn reading_section(&self) -> SectionBody {
        let SignatureFreshness::Checked {
            database_age,
            updater_state,
        } = self
        else {
            return SectionBody::from(dictionary_table([LabeledValue::new(
                "Signatures",
                match self {
                    SignatureFreshness::NotGatheredYet => "not checked yet",
                    SignatureFreshness::Checked { .. } | SignatureFreshness::Unrecognised => {
                        "unrecognised"
                    }
                },
            )]));
        };
        let built_entries = match database_built_at(*database_age) {
            Some(UnixMoment::Dated(built_at)) => vec![
                LabeledValue::new(
                    "Built",
                    ValueCell::Time {
                        at: built_at,
                        format: LocalizedTimeFormat::DateAndTime,
                    },
                ),
                LabeledValue::new("Age", ValueCell::RelativeMoment(built_at)),
            ],
            Some(UnixMoment::OutOfRange) | None => Vec::new(),
        };
        SectionBody::from(dictionary_table(
            [
                LabeledValue::new("Database", database_age_text(*database_age))
                    .level(database_age_severity(*database_age)),
            ]
            .into_iter()
            .chain(built_entries)
            .chain([LabeledValue::new("Updater", updater_text(*updater_state))
                .level(updater_severity(*updater_state))]),
        ))
    }
}
