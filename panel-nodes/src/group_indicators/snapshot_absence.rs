use sottomano_surfaces::{
    hover_cards::hover_card_body::{Section, hover_card_source_delivery::SourceDelivery},
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::SnapshotSource;

use crate::group_indicators::node_tree::node_value::MissingCause;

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
        MissingCause::from(self).status_look()
    }

    #[must_use]
    pub fn source_state(&self, source_name: &'static str) -> Section {
        match self {
            AbsenceCause::Awaiting => {
                Section::source_state(source_name, SourceDelivery::Loading, "")
            }
            AbsenceCause::SourceAbsent(absence) => {
                Section::source_state(source_name, SourceDelivery::Failed, absence.to_string())
            }
            AbsenceCause::FetchFailed(fetch_failure) => Section::source_state(
                source_name,
                SourceDelivery::Failed,
                fetch_failure.to_string(),
            ),
        }
    }
}
