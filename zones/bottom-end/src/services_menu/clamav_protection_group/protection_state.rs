use chrono::Locale;
use protection_status_proxy::{
    DaemonState, OnAccessState, ProtectionReductions, ProtectionState, ReducedSetting,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::localized_durations::relative_moment_text,
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_toml_config::severity::Severity;

use super::protection_reading_row::{ProtectionReading, UnixMoment};

fn daemon_text(daemon_state: DaemonState) -> &'static str {
    match daemon_state {
        DaemonState::Answering => "answering",
        DaemonState::ActiveNotAnswering => "not answering",
        DaemonState::Stopped => "stopped",
        DaemonState::StateUnknown => "unknown",
        DaemonState::NotSetUp => "not set up",
        DaemonState::Unrecognised => "unrecognised",
    }
}

fn daemon_severity(daemon_state: DaemonState) -> Severity {
    match daemon_state {
        DaemonState::Answering => Severity::Good,
        DaemonState::ActiveNotAnswering | DaemonState::Stopped => Severity::Critical,
        DaemonState::NotSetUp => Severity::Warning,
        DaemonState::StateUnknown | DaemonState::Unrecognised => Severity::Normal,
    }
}

fn on_access_text(on_access_state: OnAccessState) -> &'static str {
    match on_access_state {
        OnAccessState::Monitoring => "monitoring",
        OnAccessState::Stopped => "stopped",
        OnAccessState::StateUnknown => "unknown",
        OnAccessState::NotSetUp => "not set up",
        OnAccessState::Unrecognised => "unrecognised",
    }
}

fn on_access_severity(on_access_state: OnAccessState) -> Severity {
    match on_access_state {
        OnAccessState::Monitoring => Severity::Good,
        OnAccessState::Stopped | OnAccessState::NotSetUp => Severity::Warning,
        OnAccessState::StateUnknown | OnAccessState::Unrecognised => Severity::Normal,
    }
}

fn reductions_severity(protection_reductions: &ProtectionReductions) -> Severity {
    match protection_reductions {
        ProtectionReductions::NothingReduced => Severity::Good,
        ProtectionReductions::SettingsReduced { .. } => Severity::Warning,
        ProtectionReductions::ReductionsUnreadable | ProtectionReductions::Unrecognised => {
            Severity::Normal
        }
    }
}

fn earliest_restore(reduced_settings: &[ReducedSetting]) -> Option<i64> {
    reduced_settings
        .iter()
        .filter_map(|reduced_setting| match reduced_setting {
            ReducedSetting::Expiring {
                expires_at_unix_seconds,
                ..
            } => Some(*expires_at_unix_seconds),
            ReducedSetting::Permanent { .. } | ReducedSetting::Unrecognised => None,
        })
        .min()
}

fn reduced_setting_record(reduced_setting: &ReducedSetting) -> LabeledValue {
    match reduced_setting {
        ReducedSetting::Permanent { setting_name } => {
            LabeledValue::new(format!("{setting_name} reduced"), "until changed back")
        }
        ReducedSetting::Expiring {
            setting_name,
            expires_at_unix_seconds,
        } => LabeledValue::new(
            format!("{setting_name} restored"),
            UnixMoment::from(*expires_at_unix_seconds),
        ),
        ReducedSetting::Unrecognised => {
            LabeledValue::new("Unrecognised reduction", ValueCell::Blank)
        }
    }
    .level(Severity::Warning)
}

impl ProtectionReading for ProtectionState {
    const GLYPH: Phosphor = Phosphor::ShieldCheck(Weight::Regular);

    fn reading_look(&self, _clock: Clock) -> StatusLook {
        match self {
            ProtectionState::NotGatheredYet => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            ProtectionState::Gathered {
                daemon_state,
                on_access_state,
                protection_reductions,
            } => StatusLook {
                severity: [
                    daemon_severity(*daemon_state),
                    on_access_severity(*on_access_state),
                    reductions_severity(protection_reductions),
                ]
                .into_iter()
                .max()
                .unwrap_or_default(),
                ..StatusLook::default()
            },
            ProtectionState::Unrecognised => StatusLook::default(),
        }
    }

    fn reading_text(&self, clock: Clock, locale: Locale) -> String {
        let ProtectionState::Gathered {
            daemon_state,
            on_access_state,
            protection_reductions,
        } = self
        else {
            return match self {
                ProtectionState::NotGatheredYet => "checking".to_owned(),
                ProtectionState::Gathered { .. } | ProtectionState::Unrecognised => {
                    "unrecognised".to_owned()
                }
            };
        };
        match (daemon_state, on_access_state, protection_reductions) {
            (
                DaemonState::Answering,
                _,
                ProtectionReductions::SettingsReduced { reduced_settings },
            ) => match earliest_restore(reduced_settings).map(UnixMoment::from) {
                Some(UnixMoment::Dated(restored_at)) => format!(
                    "reduced, restored {}",
                    relative_moment_text(restored_at, clock.utc(), locale)
                ),
                Some(UnixMoment::OutOfRange) | None => "reduced".to_owned(),
            },
            (DaemonState::Answering, OnAccessState::Monitoring, _) => "full".to_owned(),
            (DaemonState::Answering, on_access, _) => {
                format!("on-access {}", on_access_text(*on_access))
            }
            (daemon, _, _) => format!("daemon {}", daemon_text(*daemon)),
        }
    }

    fn reading_section(&self) -> SectionBody {
        let ProtectionState::Gathered {
            daemon_state,
            on_access_state,
            protection_reductions,
        } = self
        else {
            return SectionBody::from(dictionary_table([LabeledValue::new(
                "Protection",
                match self {
                    ProtectionState::NotGatheredYet => "not checked yet",
                    ProtectionState::Gathered { .. } | ProtectionState::Unrecognised => {
                        "unrecognised"
                    }
                },
            )]));
        };
        let state_entries = [
            LabeledValue::new("Scanner daemon", daemon_text(*daemon_state))
                .level(daemon_severity(*daemon_state)),
            LabeledValue::new("On-access scanning", on_access_text(*on_access_state))
                .level(on_access_severity(*on_access_state)),
        ];
        match protection_reductions {
            ProtectionReductions::SettingsReduced { reduced_settings } => {
                SectionBody::from(dictionary_table(
                    state_entries
                        .into_iter()
                        .chain(reduced_settings.iter().map(reduced_setting_record)),
                ))
            }
            ProtectionReductions::NothingReduced => {
                SectionBody::from(dictionary_table(state_entries.into_iter().chain([
                    LabeledValue::new("Reduced settings", "none").level(Severity::Good),
                ])))
            }
            ProtectionReductions::ReductionsUnreadable | ProtectionReductions::Unrecognised => {
                SectionBody::from(dictionary_table(
                    state_entries
                        .into_iter()
                        .chain([LabeledValue::new("Reduced settings", "unreadable")]),
                ))
            }
        }
    }
}
