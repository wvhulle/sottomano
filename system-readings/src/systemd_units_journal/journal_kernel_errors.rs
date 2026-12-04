use std::{collections::HashMap, io, time::SystemTime};

use futures::{Stream, StreamExt};
use serde::Deserialize;
use sottomano_toml_config::severity::Severity;
use systemd::journal::Journal;

use crate::{
    SnapshotDelivery, SnapshotSource,
    system_protocol_clients::journal_follow::{JournalEvent, JournalFollowError, journal_windows},
    systemd_units_journal::journal_record_fields::{JournalPriority, JournalTransport},
};

impl SnapshotSource for Vec<KernelEntry> {
    type Error = JournalFollowError;
    type StreamInputs = ();

    const NAME: &'static str = "Kernel errors";

    fn delivery_stream(_key: ()) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        journal_windows::<KernelEntry>().map(SnapshotDelivery::live_push)
    }
}

#[derive(Debug, Clone)]
pub struct KernelEntry {
    pub at: SystemTime,
    pub message: String,
    pub severity: Severity,
}

#[derive(Debug, Deserialize)]
pub struct KernelRecord {
    #[serde(rename = "MESSAGE")]
    message: String,
    #[serde(rename = "PRIORITY")]
    priority: JournalPriority,
}

impl JournalEvent for KernelEntry {
    type Record = KernelRecord;

    const NAME: &'static str = "kernel";
    const OPENS_USER_JOURNALS: bool = false;

    fn add_matches(journal: &mut Journal) -> io::Result<()> {
        JournalTransport::Kernel.add_match(journal)?;
        JournalPriority::Warning.match_this_urgent_or_more(journal)
    }

    fn admit(record: KernelRecord, at: SystemTime) -> Option<Self> {
        Some(KernelEntry {
            at,
            message: record.message,
            severity: record.priority.severity(),
        })
    }

    fn at(&self) -> SystemTime {
        self.at
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelOccurrence {
    pub latest: SystemTime,
    pub message: String,
    pub count: usize,
    pub severity: Severity,
}

impl KernelOccurrence {
    pub fn follow_log_args() -> Vec<String> {
        ["-k", "-b", "-f", "-p", "warning"]
            .map(String::from)
            .to_vec()
    }

    #[must_use]
    pub fn merged_oldest_first<'entries>(
        entries: impl IntoIterator<Item = &'entries KernelEntry>,
    ) -> Vec<Self> {
        let mut by_message: HashMap<String, Self> = HashMap::new();
        for entry in entries {
            if let Some(occurrence) = by_message.get_mut(&entry.message) {
                occurrence.count += 1;
                occurrence.latest = occurrence.latest.max(entry.at);
                occurrence.severity = occurrence.severity.max(entry.severity);
            } else {
                by_message.insert(
                    entry.message.clone(),
                    KernelOccurrence {
                        latest: entry.at,
                        message: entry.message.clone(),
                        count: 1,
                        severity: entry.severity,
                    },
                );
            }
        }
        let mut occurrences: Vec<_> = by_message.into_values().collect();
        occurrences.sort_by_key(|occurrence| occurrence.latest);
        occurrences
    }
}
