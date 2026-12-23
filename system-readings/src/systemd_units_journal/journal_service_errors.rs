use std::{collections::HashMap, io, time::SystemTime};

use futures::{Stream, StreamExt};
use serde::Deserialize;
use serde_with::{DisplayFromStr, serde_as};
use sottomano_toml_config::severity::Severity;
use systemd::journal::Journal;

use crate::{
    ReadCadence, Source,
    system_protocol_clients::journal_follow::{JournalEvent, JournalFollowError, journal_windows},
    systemd_units_journal::journal_record_fields::{
        JournalPriority, JournalTransport, LoggingUnit, MessageId, OwningUnit,
        disjunctive_journal_matches,
    },
};

#[derive(Debug, Clone, Hash)]
pub struct ServiceErrorEntriesSource;

impl Source for ServiceErrorEntriesSource {
    type Value = Vec<ServiceErrorEntry>;
    type SourceError = JournalFollowError;

    const NAME: &'static str = "Service errors";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Vec<ServiceErrorEntry>, Self::SourceError>> + Send + 'static
    {
        journal_windows::<ServiceErrorEntry>(()).fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

const SERVICE_UNIT_SUFFIX: &str = ".service";

#[serde_as]
#[derive(Debug, Deserialize)]
pub struct ServiceErrorRecord {
    #[serde(rename = "MESSAGE")]
    message: String,
    #[serde(rename = "PRIORITY")]
    #[serde_as(as = "DisplayFromStr")]
    priority: JournalPriority,
    #[serde(rename = "_TRANSPORT")]
    transport: JournalTransport,
    #[serde(rename = "MESSAGE_ID")]
    message_id: Option<MessageId>,
    #[serde(flatten)]
    unit: LoggingUnit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceErrorEntry {
    pub at: SystemTime,
    pub unit: OwningUnit,
    pub message: String,
    pub severity: Severity,
}

impl JournalEvent for ServiceErrorEntry {
    type Record = ServiceErrorRecord;
    type MatchInputs = ();

    const NAME: &'static str = "service error";
    const OPENS_USER_JOURNALS: bool = true;

    fn add_matches(journal: &mut Journal, (): &()) -> io::Result<()> {
        JournalPriority::Error.match_this_urgent_or_more(journal)
    }

    fn admit(record: ServiceErrorRecord, at: SystemTime) -> Option<Self> {
        if record.transport == JournalTransport::Kernel
            || record.message_id == Some(MessageId::COREDUMP)
        {
            return None;
        }
        let unit = record
            .unit
            .owning_unit()
            .filter(|unit| unit.name().ends_with(SERVICE_UNIT_SUFFIX))?;
        Some(ServiceErrorEntry {
            at,
            unit,
            message: record.message,
            severity: record.priority.severity(),
        })
    }

    fn at(&self) -> SystemTime {
        self.at
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitErrors {
    pub unit: OwningUnit,
    pub latest: SystemTime,
    pub latest_message: String,
    pub count: usize,
    pub severity: Severity,
}

#[derive(Debug, Clone)]
pub struct ServiceErrors {
    pub entry_count: usize,
    pub by_unit_oldest_first: Vec<UnitErrors>,
}

impl<'entries> FromIterator<&'entries ServiceErrorEntry> for ServiceErrors {
    fn from_iter<Entries: IntoIterator<Item = &'entries ServiceErrorEntry>>(
        entries: Entries,
    ) -> Self {
        let by_unit_oldest_first = errors_by_unit(entries);
        Self {
            entry_count: by_unit_oldest_first
                .iter()
                .map(|unit_errors| unit_errors.count)
                .sum(),
            by_unit_oldest_first,
        }
    }
}

impl ServiceErrors {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entry_count == 0
    }

    pub fn follow_log_args(&self) -> Vec<String> {
        ["-b", "-f", "-n", "all", "-p", "err"]
            .map(String::from)
            .into_iter()
            .chain(disjunctive_journal_matches(
                self.by_unit_oldest_first
                    .iter()
                    .map(|errors| errors.unit.logged_by_match()),
            ))
            .collect()
    }
}

fn errors_by_unit<'entries>(
    entries: impl IntoIterator<Item = &'entries ServiceErrorEntry>,
) -> Vec<UnitErrors> {
    let mut by_unit: HashMap<OwningUnit, UnitErrors> = HashMap::new();
    for entry in entries {
        if let Some(errors) = by_unit.get_mut(&entry.unit) {
            errors.count += 1;
            errors.severity = errors.severity.max(entry.severity);
            if entry.at >= errors.latest {
                errors.latest = entry.at;
                errors.latest_message.clone_from(&entry.message);
            }
        } else {
            by_unit.insert(
                entry.unit.clone(),
                UnitErrors {
                    unit: entry.unit.clone(),
                    latest: entry.at,
                    latest_message: entry.message.clone(),
                    count: 1,
                    severity: entry.severity,
                },
            );
        }
    }
    let mut units: Vec<_> = by_unit.into_values().collect();
    units.sort_by_key(|errors| errors.latest);
    units
}
