use std::{collections::HashMap, io, time::SystemTime};

use futures::{Stream, StreamExt, TryStreamExt};
use serde::Deserialize;
use serde_with::{DisplayFromStr, serde_as};
use sottomano_toml_config::severity::Severity;
use systemd::journal::Journal;

use crate::{
    ReadCadence, Source,
    system_protocol_clients::journal_follow::{
        EVENT_HORIZON, JournalEvent, JournalFollowError, journal_windows,
    },
    systemd_units_journal::journal_record_fields::{JournalPriority, JournalTransport},
};

#[derive(Debug, Clone, Hash)]
pub struct RepeatedKernelMessagesSource;

impl Source for RepeatedKernelMessagesSource {
    type Value = Vec<RepeatedKernelMessage>;
    type SourceError = JournalFollowError;

    const NAME: &'static str = "Kernel errors";

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Vec<RepeatedKernelMessage>, Self::SourceError>> + Send + 'static
    {
        journal_windows::<KernelEntry>(())
            .map_ok(repeated_kernel_messages)
            .fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

#[derive(Debug, Clone)]
pub struct KernelEntry {
    pub at: SystemTime,
    pub message: String,
    pub severity: Severity,
}

#[serde_as]
#[derive(Debug, Deserialize)]
pub struct KernelRecord {
    #[serde(rename = "MESSAGE")]
    message: String,
    #[serde(rename = "PRIORITY")]
    #[serde_as(as = "DisplayFromStr")]
    priority: JournalPriority,
}

impl JournalEvent for KernelEntry {
    type Record = KernelRecord;
    type MatchInputs = ();

    const NAME: &'static str = "kernel";
    const OPENS_USER_JOURNALS: bool = false;

    fn add_matches(journal: &mut Journal, (): &()) -> io::Result<()> {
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LoggedSeverity {
    at: SystemTime,
    severity: Severity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepeatedKernelMessage {
    message: String,
    logged: Vec<LoggedSeverity>,
}

#[must_use]
pub fn live_kernel_occurrences(
    repeated_messages: &[RepeatedKernelMessage],
    now: SystemTime,
) -> Vec<KernelOccurrence> {
    let mut occurrences: Vec<KernelOccurrence> = repeated_messages
        .iter()
        .filter_map(|repeated_message| {
            let recent_repeats = || {
                repeated_message
                    .logged
                    .iter()
                    .filter(|logged| logged.at + EVENT_HORIZON > now)
            };
            let latest = recent_repeats().map(|logged| logged.at).max()?;
            Some(KernelOccurrence {
                latest,
                message: repeated_message.message.clone(),
                count: recent_repeats().count(),
                severity: recent_repeats()
                    .map(|logged| logged.severity)
                    .fold(Severity::Normal, Ord::max),
            })
        })
        .collect();
    occurrences.sort_by_key(|occurrence| occurrence.latest);
    occurrences
}

fn repeated_kernel_messages(entries: Vec<KernelEntry>) -> Vec<RepeatedKernelMessage> {
    entries
        .into_iter()
        .fold(
            HashMap::<String, Vec<LoggedSeverity>>::new(),
            |mut logged_by_message, entry| {
                logged_by_message
                    .entry(entry.message)
                    .or_default()
                    .push(LoggedSeverity {
                        at: entry.at,
                        severity: entry.severity,
                    });
                logged_by_message
            },
        )
        .into_iter()
        .map(|(message, logged)| RepeatedKernelMessage { message, logged })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn kernel_entry(message: &str, logged_after: Duration, severity: Severity) -> KernelEntry {
        KernelEntry {
            at: SystemTime::UNIX_EPOCH + logged_after,
            message: message.to_owned(),
            severity,
        }
    }

    #[test]
    fn an_expired_repeat_leaves_the_count_and_severity_of_its_message() {
        let repeated_messages = repeated_kernel_messages(vec![
            kernel_entry("martian source", Duration::from_secs(0), Severity::Critical),
            kernel_entry("martian source", Duration::from_mins(10), Severity::Warning),
            kernel_entry("martian source", Duration::from_mins(20), Severity::Warning),
        ]);
        let after_first_expired = SystemTime::UNIX_EPOCH + EVENT_HORIZON + Duration::from_mins(5);
        let occurrences = live_kernel_occurrences(&repeated_messages, after_first_expired);
        assert_eq!(occurrences.len(), 1);
        let occurrence = &occurrences[0];
        assert_eq!(occurrence.count, 2);
        assert_eq!(occurrence.severity, Severity::Warning);
        assert_eq!(
            occurrence.latest,
            SystemTime::UNIX_EPOCH + Duration::from_mins(20)
        );
    }
}
