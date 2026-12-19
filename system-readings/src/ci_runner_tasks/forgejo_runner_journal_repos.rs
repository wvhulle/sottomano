use std::{io, time::SystemTime};

use serde::Deserialize;
use systemd::journal::Journal;

use super::forgejo_runner_container_names::ForgejoTaskId;
use crate::{
    ci_runner_tasks::TaskWebLog, system_protocol_clients::journal_follow::JournalEvent,
    systemd_units_journal::journal_record_fields::LoggingUnit,
};

const SYSLOG_IDENTIFIER_FIELD: &str = "SYSLOG_IDENTIFIER";
const RUNNER_SYSLOG_IDENTIFIER: &str = "forgejo-runner";

#[derive(Debug, Deserialize)]
pub struct ForgejoTaskStartRecord {
    #[serde(rename = "MESSAGE")]
    message: String,
    #[serde(flatten)]
    unit: LoggingUnit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgejoTaskStart {
    at: SystemTime,
    pub(super) unit_name: String,
    pub(super) task_id: ForgejoTaskId,
    pub(super) repository: String,
    pub(super) actions_page: TaskWebLog,
}

struct ParsedTaskStart<'message> {
    task_id: ForgejoTaskId,
    repository: &'message str,
    actions_page: TaskWebLog,
}

fn parse_task_start_message(message: &str) -> Option<ParsedTaskStart<'_>> {
    let (_, after_task) = message.split_once("task ")?;
    let (task_id, after_repo) = after_task.split_once(" repo is ")?;
    let mut repo_words = after_repo.split_whitespace();
    let repository = repo_words.next()?;
    let actions_page = repo_words.map(|word| word.trim_end_matches('"')).fold(
        TaskWebLog::NotKnown,
        |actions_page, word| {
            if word.starts_with("http") {
                TaskWebLog::Linked(format!(
                    "{}/{repository}/actions",
                    word.trim_end_matches('/')
                ))
            } else {
                actions_page
            }
        },
    );
    Some(ParsedTaskStart {
        task_id: task_id
            .parse()
            .inspect_err(|parse_failure| {
                tracing::warn!(
                    "forgejo runner: task id {task_id} in {message} is malformed: {parse_failure}"
                );
            })
            .ok()?,
        repository,
        actions_page,
    })
}

impl JournalEvent for ForgejoTaskStart {
    type Record = ForgejoTaskStartRecord;
    type MatchInputs = ();

    const NAME: &'static str = "forgejo task start";
    const OPENS_USER_JOURNALS: bool = false;

    fn add_matches(journal: &mut Journal, (): &()) -> io::Result<()> {
        journal.match_add(SYSLOG_IDENTIFIER_FIELD, RUNNER_SYSLOG_IDENTIFIER)?;
        Ok(())
    }

    fn admit(record: ForgejoTaskStartRecord, at: SystemTime) -> Option<Self> {
        let parsed = parse_task_start_message(&record.message)?;
        Some(ForgejoTaskStart {
            at,
            task_id: parsed.task_id,
            repository: parsed.repository.to_owned(),
            actions_page: parsed.actions_page,
            unit_name: record.unit.owning_unit()?.name().to_owned(),
        })
    }

    fn at(&self) -> SystemTime {
        self.at
    }
}
