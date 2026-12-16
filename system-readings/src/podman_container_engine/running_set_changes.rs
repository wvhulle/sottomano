use std::{
    io,
    time::{Duration, SystemTime},
};

use futures::{Stream, StreamExt};
use serde::Deserialize;
use systemd::journal::Journal;

use crate::{
    source_loops::debounced,
    system_protocol_clients::journal_follow::{JournalEvent, JournalFollowError, journal_windows},
};

const PODMAN_TYPE_FIELD: &str = "PODMAN_TYPE";
const CONTAINER_PODMAN_TYPE: &str = "container";
const RUNNING_SET_EVENTS: [&str; 5] = ["create", "start", "stop", "died", "remove"];
const TRIGGER_BURST_GAP: Duration = Duration::from_secs(1);

#[derive(Debug, Deserialize)]
pub(crate) struct PodmanEventRecord {
    #[serde(rename = "PODMAN_EVENT")]
    podman_event: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RunningSetChange {
    at: SystemTime,
}

impl JournalEvent for RunningSetChange {
    type Record = PodmanEventRecord;
    type MatchInputs = ();

    const NAME: &'static str = "podman container event";
    const OPENS_USER_JOURNALS: bool = true;

    fn add_matches(journal: &mut Journal, (): &()) -> io::Result<()> {
        journal.match_add(PODMAN_TYPE_FIELD, CONTAINER_PODMAN_TYPE)?;
        Ok(())
    }

    fn admit(record: PodmanEventRecord, at: SystemTime) -> Option<Self> {
        RUNNING_SET_EVENTS
            .contains(&record.podman_event.as_str())
            .then_some(RunningSetChange { at })
    }

    fn at(&self) -> SystemTime {
        self.at
    }

    fn expires_at(&self) -> SystemTime {
        self.at
    }
}

pub(crate) fn running_set_triggers() -> impl Stream<Item = Result<(), JournalFollowError>> + Send {
    debounced(
        journal_windows::<RunningSetChange>(()).map(|window| window.map(drop)),
        TRIGGER_BURST_GAP,
    )
}
