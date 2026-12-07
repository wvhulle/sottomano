use sottomano_surfaces::{
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::SourceDelivery},
    shell_theme::status_look::{Activity, StatusLook},
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::severity::Severity;

pub enum Staleness<S: SnapshotSource> {
    Current,
    StaleAfterFailure(S::Error),
}

pub enum AbsenceCause<S: SnapshotSource> {
    Awaiting,
    SourceAbsent(S::Error),
    FetchFailed(S::Error),
}

impl<S: SnapshotSource> AbsenceCause<S> {
    #[must_use]
    pub fn shown_status_look(&self) -> StatusLook {
        match self {
            AbsenceCause::Awaiting => StatusLook {
                activity: Activity::Pending,
                ..StatusLook::default()
            },
            AbsenceCause::SourceAbsent(_) => StatusLook {
                activity: Activity::Off,
                ..StatusLook::default()
            },
            AbsenceCause::FetchFailed(_) => StatusLook {
                activity: Activity::Off,
                severity: Severity::Critical,
            },
        }
    }

    #[must_use]
    pub fn source_state(&self) -> Section {
        match self {
            AbsenceCause::Awaiting => Section::source_state::<S>(SourceDelivery::Loading, ""),
            AbsenceCause::SourceAbsent(absence) => {
                Section::source_state::<S>(SourceDelivery::Failed, absence.to_string())
            }
            AbsenceCause::FetchFailed(fetch_failure) => {
                Section::source_state::<S>(SourceDelivery::Failed, fetch_failure.to_string())
            }
        }
    }
}
