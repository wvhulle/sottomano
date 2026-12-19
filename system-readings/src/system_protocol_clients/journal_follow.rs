use std::{
    collections::VecDeque,
    io,
    os::fd::RawFd,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use futures::{Stream, TryStreamExt, future::ready, stream};
use serde::de::DeserializeOwned;
use systemd::journal::{Journal, JournalRecord, JournalWaitResult, OpenOptions};
use tokio::{
    io::{Interest, unix::AsyncFd},
    runtime,
    sync::mpsc::{self, error::SendError},
};
use tokio_stream::wrappers::ReceiverStream;

use crate::{
    SourcePresence, StateChange, system_protocol_clients::text_field_records::decode_text_fields,
};

pub const EVENT_HORIZON: Duration = Duration::from_secs(3600);

pub trait JournalEvent: Clone + Send + 'static {
    type Record: DeserializeOwned;
    type MatchInputs: Send + 'static;

    const NAME: &'static str;
    const OPENS_USER_JOURNALS: bool;

    fn add_matches(journal: &mut Journal, match_inputs: &Self::MatchInputs) -> io::Result<()>;

    fn admit(record: Self::Record, at: SystemTime) -> Option<Self>;

    fn at(&self) -> SystemTime;

    fn expires_at(&self) -> SystemTime {
        self.at() + EVENT_HORIZON
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JournalFollowError {
    #[error("cannot open the journal: {0}")]
    OpenFailed(io::ErrorKind),
    #[error("stopped following the journal: {0}")]
    FollowingStopped(io::ErrorKind),
}

type WindowDelivery<E> = Result<Vec<E>, JournalFollowError>;

pub fn journal_windows<E: JournalEvent>(
    match_inputs: E::MatchInputs,
) -> impl Stream<Item = WindowDelivery<E>> + Send {
    stream::once(ready(spawn_journal_follower::<E>(match_inputs)))
        .map_ok(ReceiverStream::new)
        .try_flatten()
}

fn spawn_journal_follower<E: JournalEvent>(
    match_inputs: E::MatchInputs,
) -> Result<mpsc::Receiver<WindowDelivery<E>>, JournalFollowError> {
    let (window_sender, window_receiver) = mpsc::channel(16);
    thread::Builder::new()
        .name(format!("journal:{}", E::NAME))
        .spawn(move || {
            let follower_span = tracing::debug_span!("journal_follower", event = E::NAME);
            let _entered_follower = follower_span.enter();
            let Err(follow_failure) = follow_journal::<E>(&window_sender, &match_inputs) else {
                return;
            };
            if let Err(SendError(_undelivered_failure)) =
                window_sender.blocking_send(Err(follow_failure))
            {
                tracing::debug!(
                    event = E::NAME,
                    "journal follower failed after its consumer left"
                );
            }
        })
        .map_err(|spawn_failure| JournalFollowError::OpenFailed(spawn_failure.kind()))?;
    Ok(window_receiver)
}

fn follow_journal<E: JournalEvent>(
    window_sender: &mpsc::Sender<WindowDelivery<E>>,
    match_inputs: &E::MatchInputs,
) -> Result<(), JournalFollowError> {
    let follower_runtime = runtime::Builder::new_current_thread()
        .enable_io()
        .build()
        .map_err(|runtime_failure| JournalFollowError::OpenFailed(runtime_failure.kind()))?;
    follower_runtime.block_on(follow_until_consumer_leaves::<E>(
        window_sender,
        match_inputs,
    ))
}

async fn follow_until_consumer_leaves<E: JournalEvent>(
    window_sender: &mpsc::Sender<WindowDelivery<E>>,
    match_inputs: &E::MatchInputs,
) -> Result<(), JournalFollowError> {
    let mut journal = tracing::debug_span!("journal_open")
        .in_scope(|| WindowedJournal::<E>::open(match_inputs))
        .map_err(|open_failure| JournalFollowError::OpenFailed(open_failure.kind()))?;
    loop {
        if let Err(SendError(_undelivered_window)) = window_sender.send(Ok(journal.events())).await
        {
            return Ok(());
        }
        tokio::select! {
            biased;
            () = window_sender.closed() => return Ok(()),
            window_change = journal.window_change() => window_change
                .map_err(|wait_failure| JournalFollowError::FollowingStopped(wait_failure.kind()))?,
        }
    }
}

struct WindowedJournal<E> {
    journal_readiness: AsyncFd<RawFd>,
    journal: Journal,
    window: EventWindow<E>,
}

impl<E: JournalEvent> WindowedJournal<E> {
    fn open(match_inputs: &E::MatchInputs) -> io::Result<Self> {
        let mut journal = OpenOptions::default()
            .system(true)
            .current_user(E::OPENS_USER_JOURNALS)
            .open()?;
        E::add_matches(&mut journal, match_inputs)?;
        let journal_readiness =
            unsafe { AsyncFd::register_with_interest(journal.fd()?, Interest::READABLE) }?;
        let mut windowed = Self {
            journal_readiness,
            journal,
            window: EventWindow::default(),
        };
        windowed.rebuild_from_horizon()?;
        Ok(windowed)
    }

    fn events(&self) -> Vec<E> {
        self.window.events.iter().cloned().collect()
    }

    async fn window_change(&mut self) -> io::Result<()> {
        loop {
            self.journal_readiness.readable().await?.clear_ready();
            let _entered_wakeup = tracing::debug_span!("journal_wakeup").entered();
            let journal_change = match self.journal.process()? {
                JournalWaitResult::Append => self.read_appended(),
                JournalWaitResult::Invalidate => {
                    self.rebuild_from_horizon()?;
                    StateChange::Changed
                }
                JournalWaitResult::Nop => StateChange::Unchanged,
            };
            if journal_change == StateChange::Changed {
                self.window.prune_expired(SystemTime::now());
                return Ok(());
            }
        }
    }

    fn rebuild_from_horizon(&mut self) -> io::Result<()> {
        let _entered_rebuild = tracing::debug_span!("journal_rebuild_from_horizon").entered();
        self.window = EventWindow::default();
        let cutoff_usec = horizon_cutoff_usec().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "system clock precedes the event horizon",
            )
        })?;
        self.journal.seek_realtime_usec(cutoff_usec)?;
        self.read_appended();
        Ok(())
    }

    fn read_appended(&mut self) -> StateChange {
        let mut appended = StateChange::Unchanged;
        while let Ok(Some(record)) = self.journal.next_entry() {
            let Ok(at) = self.journal.timestamp() else {
                continue;
            };
            if let Some(event) = admitted_event(record, at) {
                self.window.events.push_back(event);
                appended = StateChange::Changed;
            }
        }
        appended
    }
}

fn admitted_event<E: JournalEvent>(record: JournalRecord, at: SystemTime) -> Option<E> {
    decode_text_fields(record)
        .inspect_err(|error| tracing::debug!(record = E::NAME, %error, "journal: malformed record"))
        .ok()
        .and_then(|record| E::admit(record, at))
}

struct EventWindow<E> {
    events: VecDeque<E>,
}

impl<E> Default for EventWindow<E> {
    fn default() -> Self {
        Self {
            events: VecDeque::new(),
        }
    }
}

impl<E: JournalEvent> EventWindow<E> {
    fn prune_expired(&mut self, now: SystemTime) {
        self.events.retain(|event| event.expires_at() > now);
    }
}

pub fn unexpired_events<E: JournalEvent>(
    events: &[E],
    now: SystemTime,
) -> impl Iterator<Item = &E> {
    events.iter().filter(move |event| event.expires_at() > now)
}

fn horizon_cutoff_usec() -> Option<u64> {
    let cutoff = SystemTime::now().checked_sub(EVENT_HORIZON)?;
    let since_epoch = cutoff
        .duration_since(UNIX_EPOCH)
        .inspect_err(|clock_failure| {
            tracing::warn!(error = %clock_failure, "journal: horizon before the unix epoch");
        })
        .ok()?;
    u64::try_from(since_epoch.as_micros())
        .inspect_err(|range_failure| {
            tracing::warn!(?since_epoch, error = %range_failure, "journal: horizon out of range");
        })
        .ok()
}

#[cfg(test)]
pub fn journal_record<'fields>(
    fields: impl IntoIterator<Item = (&'fields str, &'fields str)>,
) -> JournalRecord {
    fields
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect()
}

impl From<JournalFollowError> for SourcePresence {
    fn from(_failure: JournalFollowError) -> Self {
        SourcePresence::Present
    }
}
