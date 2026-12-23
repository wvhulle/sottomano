use std::{io, time::SystemTime};

use futures::{Stream, StreamExt};
use serde::Deserialize;
use serde_with::{DisplayFromStr, serde_as};
use sottomano_toml_config::severity::Severity;
use systemd::journal::Journal;

use crate::{
    ReadCadence, Source,
    system_protocol_clients::journal_follow::{JournalEvent, JournalFollowError, journal_windows},
    systemd_units_journal::{SystemdUnitScope, journal_record_fields::JournalPriority},
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BusDaemonJournal {
    pub daemon_unit: String,
    pub unit_scope: SystemdUnitScope,
}

#[serde_as]
#[derive(Debug, Deserialize)]
pub struct BusDaemonRecord {
    #[serde(rename = "MESSAGE")]
    message: String,
    #[serde(rename = "PRIORITY")]
    #[serde_as(as = "DisplayFromStr")]
    priority: JournalPriority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusDaemonWarning {
    pub at: SystemTime,
    pub message: String,
    pub severity: Severity,
}

impl JournalEvent for BusDaemonWarning {
    type Record = BusDaemonRecord;
    type MatchInputs = BusDaemonJournal;

    const NAME: &'static str = "bus daemon warning";
    const OPENS_USER_JOURNALS: bool = true;

    fn add_matches(journal: &mut Journal, daemon_journal: &BusDaemonJournal) -> io::Result<()> {
        journal.match_add(
            daemon_journal.unit_scope.journal_logged_by_field(),
            daemon_journal.daemon_unit.as_str(),
        )?;
        JournalPriority::Warning.match_this_urgent_or_more(journal)
    }

    fn admit(record: BusDaemonRecord, at: SystemTime) -> Option<Self> {
        Some(BusDaemonWarning {
            at,
            message: record.message,
            severity: record.priority.severity(),
        })
    }

    fn at(&self) -> SystemTime {
        self.at
    }
}

#[derive(Debug, Clone, Hash)]
pub struct BusDaemonWarningsSource {
    pub daemon_journal: BusDaemonJournal,
}

impl Source for BusDaemonWarningsSource {
    type Value = Vec<BusDaemonWarning>;
    type SourceError = JournalFollowError;

    const NAME: &'static str = "Bus daemon warnings";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Vec<BusDaemonWarning>, Self::SourceError>> + Send + 'static {
        let daemon_journal = self.daemon_journal;
        journal_windows::<BusDaemonWarning>(daemon_journal).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}
