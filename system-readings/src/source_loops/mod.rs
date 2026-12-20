#![expect(
    clippy::disallowed_methods,
    reason = "the source loops are the one place that owns timers; every wait is read from a \
              source trait"
)]

mod poll_loop;
mod push_poll_loop;

use std::{
    collections::VecDeque,
    future::Future,
    io,
    pin::Pin,
    task::{Context, Poll, ready as ready_poll},
    time::{Duration, Instant},
};

use futures::{
    FutureExt, Stream, StreamExt,
    future::{Either, ready},
    stream::{self, Fuse, FusedStream},
};
use futures_rx::RxExt;
use pin_project_lite::pin_project;
use sottomano_system_ids::ProcessId;
use tokio::{
    sync::watch,
    task::yield_now,
    time::{Instant as TokioClockInstant, Sleep, sleep, sleep_until},
};

pub use self::{poll_loop::poll_loop, push_poll_loop::push_poll_loop};
use crate::{
    PushedSource, ReadOnceSource, Source, SourcePresence,
    system_protocol_clients::pidfd_process_exits::exits_of_watched,
};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ChangeWatchFailure {
    #[error("file watch stopped: {0}")]
    FileWatch(io::ErrorKind),
    #[error("signal subscription stopped: {0}")]
    SignalSubscription(#[from] zbus::Error),
}

impl From<io::Error> for ChangeWatchFailure {
    fn from(watch_failure: io::Error) -> Self {
        Self::FileWatch(watch_failure.kind())
    }
}

pub struct ExitWatchedReading<Sample> {
    pub sample: Sample,
    pub live_processes: Vec<ProcessId>,
}

pub struct CarriedRead<State, Fetch> {
    pub carried_state: State,
    pub read_outcome: Fetch,
}

pin_project! {
    struct UncarriedRead<ReadFuture> {
        #[pin]
        read_future: ReadFuture,
    }
}

impl<ReadFuture: Future> Future for UncarriedRead<ReadFuture> {
    type Output = CarriedRead<(), ReadFuture::Output>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        self.project()
            .read_future
            .poll(context)
            .map(|read_outcome| CarriedRead {
                carried_state: (),
                read_outcome,
            })
    }
}

fn uncarried_reads<ReadFuture>(
    mut read: impl FnMut() -> ReadFuture,
) -> impl FnMut(()) -> UncarriedRead<ReadFuture> {
    move |()| UncarriedRead {
        read_future: read(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RereadSchedule {
    WaitForTrigger,
    RecheckAt(Instant),
}

pub trait ChangeTriggerStreams<TriggerFailure>:
    Stream<Item = Result<(), TriggerFailure>> + Sized + Send + 'static
{
    fn triggered_rereads<Sample, Failure, ReadFuture>(
        self,
        read: impl FnMut() -> ReadFuture + Send + 'static,
    ) -> impl Stream<Item = Result<Sample, Failure>> + Send
    where
        Sample: Send + 'static,
        Failure: Send + 'static,
        TriggerFailure: Into<Failure>,
        ReadFuture: Future<Output = Result<Sample, Failure>> + Send + 'static,
    {
        self.paced_rereads(Duration::ZERO, read, |_| RereadSchedule::WaitForTrigger)
    }

    fn exit_or_triggered_rereads<Sample, Failure, ReadFuture>(
        self,
        mut read: impl FnMut() -> ReadFuture + Send + 'static,
    ) -> impl Stream<Item = Result<Sample, Failure>> + Send
    where
        Sample: Send + 'static,
        Failure: Send + 'static,
        TriggerFailure: Into<Failure> + From<ChangeWatchFailure> + Send + 'static,
        ReadFuture: Future<Output = Result<ExitWatchedReading<Sample>, Failure>> + Send + 'static,
    {
        let (watched_sender, watched_receiver) = watch::channel(Vec::new());
        stream::select(
            self,
            exits_of_watched(watched_receiver).map(|exit| exit.map_err(TriggerFailure::from)),
        )
        .triggered_rereads(move || {
            let reading = read();
            let watched_sender = watched_sender.clone();
            async move {
                let ExitWatchedReading {
                    sample,
                    live_processes,
                } = reading.await?;
                watched_sender.send_replace(live_processes);
                Ok(sample)
            }
        })
    }

    fn paced_rereads<Sample, Failure, ReadFuture>(
        self,
        minimum_trigger_gap: Duration,
        read: impl FnMut() -> ReadFuture + Send + 'static,
        recheck_after: impl FnMut(&Result<Sample, Failure>) -> RereadSchedule + Send + 'static,
    ) -> impl Stream<Item = Result<Sample, Failure>> + Send
    where
        Sample: Send + 'static,
        Failure: Send + 'static,
        TriggerFailure: Into<Failure>,
        ReadFuture: Future<Output = Result<Sample, Failure>> + Send + 'static,
    {
        self.paced_rereads_carrying(
            minimum_trigger_gap,
            (),
            uncarried_reads(read),
            recheck_after,
        )
    }

    fn paced_rereads_carrying<State, Sample, Failure, ReadFuture>(
        self,
        minimum_trigger_gap: Duration,
        carried_state: State,
        read: impl FnMut(State) -> ReadFuture + Send + 'static,
        recheck_after: impl FnMut(&Result<Sample, Failure>) -> RereadSchedule + Send + 'static,
    ) -> impl Stream<Item = Result<Sample, Failure>> + Send
    where
        State: Send + 'static,
        Sample: Send + 'static,
        Failure: Send + 'static,
        TriggerFailure: Into<Failure>,
        ReadFuture: Future<Output = CarriedRead<State, Result<Sample, Failure>>> + Send,
    {
        RereadOnTrigger {
            triggers: self.fuse(),
            minimum_trigger_gap,
            recheck_after,
            read,
            carried_state: Some(carried_state),
            trigger_failures: VecDeque::new(),
            sample: None,
            cooldown: None,
            deadline: None,
            triggered: true,
        }
    }
}

impl<TriggerFailure, TriggerStream> ChangeTriggerStreams<TriggerFailure> for TriggerStream where
    TriggerStream: Stream<Item = Result<(), TriggerFailure>> + Send + 'static
{
}

pin_project! {
    struct RereadOnTrigger<TriggerStream, Failure, State, RecheckFn, ReadFn, ReadFuture> {
        #[pin]
        triggers: Fuse<TriggerStream>,
        minimum_trigger_gap: Duration,
        recheck_after: RecheckFn,
        read: ReadFn,
        carried_state: Option<State>,
        trigger_failures: VecDeque<Failure>,
        #[pin]
        sample: Option<ReadFuture>,
        #[pin]
        cooldown: Option<Sleep>,
        #[pin]
        deadline: Option<Sleep>,
        triggered: bool,
    }
}

impl<TriggerStream, TriggerFailure, Failure, State, Sample, RecheckFn, ReadFn, ReadFuture> Stream
    for RereadOnTrigger<TriggerStream, Failure, State, RecheckFn, ReadFn, ReadFuture>
where
    TriggerStream: Stream<Item = Result<(), TriggerFailure>>,
    TriggerFailure: Into<Failure>,
    RecheckFn: FnMut(&Result<Sample, Failure>) -> RereadSchedule,
    ReadFn: FnMut(State) -> ReadFuture,
    ReadFuture: Future<Output = CarriedRead<State, Result<Sample, Failure>>>,
{
    type Item = Result<Sample, Failure>;

    fn poll_next(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Sample, Failure>>> {
        let mut projected = self.project();
        while let Poll::Ready(Some(trigger)) = projected.triggers.as_mut().poll_next(context) {
            match trigger {
                Ok(()) => *projected.triggered = true,
                Err(trigger_failure) => {
                    projected.trigger_failures.push_back(trigger_failure.into());
                }
            }
        }
        if let Some(trigger_failure) = projected.trigger_failures.pop_front() {
            return Poll::Ready(Some(Err(trigger_failure)));
        }
        if let Some(cooldown) = projected.cooldown.as_mut().as_pin_mut()
            && cooldown.poll(context).is_ready()
        {
            projected.cooldown.set(None);
        }
        if let Some(deadline) = projected.deadline.as_mut().as_pin_mut()
            && deadline.poll(context).is_ready()
        {
            *projected.triggered = true;
            projected.deadline.set(None);
            projected.cooldown.set(None);
        }
        if projected.sample.is_none() {
            if !*projected.triggered {
                return if projected.triggers.is_terminated() && projected.deadline.is_none() {
                    Poll::Ready(None)
                } else {
                    Poll::Pending
                };
            }
            if projected.cooldown.is_some() {
                return Poll::Pending;
            }
            *projected.triggered = false;
            if !projected.minimum_trigger_gap.is_zero() {
                projected
                    .cooldown
                    .set(Some(sleep(*projected.minimum_trigger_gap)));
                if let Some(cooldown) = projected.cooldown.as_mut().as_pin_mut()
                    && cooldown.poll(context).is_ready()
                {
                    projected.cooldown.set(None);
                }
            }
            let carried_state = projected
                .carried_state
                .take()
                .expect("the carried state is back whenever no read is in flight");
            projected.sample.set(Some((projected.read)(carried_state)));
        }
        let Some(sample) = projected.sample.as_mut().as_pin_mut() else {
            return Poll::Pending;
        };
        let CarriedRead {
            carried_state,
            read_outcome: produced,
        } = ready_poll!(sample.poll(context));
        projected.sample.set(None);
        *projected.carried_state = Some(carried_state);
        let next_deadline = match (projected.recheck_after)(&produced) {
            RereadSchedule::WaitForTrigger => None,
            RereadSchedule::RecheckAt(recheck_instant) => Some(sleep_until(recheck_instant.into())),
        };
        projected.deadline.set(next_deadline);
        Poll::Ready(Some(produced))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureReread {
    OnTrigger,
    AfterPeriod(Duration),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplingNeed {
    KeepSampling,
    Settled,
}

fn gated<Gated, Inner>(
    inputs: Gated::SourceInputs,
    mut start: impl FnMut(Gated::SourceInputs) -> Inner + Send + 'static,
) -> impl Stream<Item = Result<Gated, Gated::SourceError>> + Send + 'static
where
    Gated: Source,
    Inner: Stream<Item = Result<Gated, Gated::SourceError>> + Send + 'static,
{
    Gated::gate(&inputs).enumerate().switch_map(move |(earlier_gate_states, gate_state)| match gate_state {
        Ok(()) => {
            if earlier_gate_states > 0 {
                tracing::debug!(source = Gated::NAME, "gate opened");
            }
            Either::Left(start(inputs.clone()).inspect(|read_outcome| {
                if let Err(read_failure) = read_outcome
                    && SourcePresence::Present == read_failure.clone().into()
                {
                    tracing::warn!(source = Gated::NAME, error = %read_failure, "source read failed");
                }
            }))
        }
        Err(closed_reason) => {
            tracing::debug!(source = Gated::NAME, error = %closed_reason, "gate closed");
            Either::Right(stream::once(ready(Err(closed_reason))))
        }
    })
}

pub fn nested_gate<Failure, InnerGate>(
    outer_gate: impl Stream<Item = Result<(), Failure>> + Send + 'static,
    mut inner_gate: impl FnMut() -> InnerGate + Send + 'static,
) -> impl Stream<Item = Result<(), Failure>> + Send + 'static
where
    Failure: Send + 'static,
    InnerGate: Stream<Item = Result<(), Failure>> + Send + 'static,
{
    outer_gate.switch_map(move |outer_state| match outer_state {
        Ok(()) => Either::Left(inner_gate()),
        Err(closed_reason) => Either::Right(stream::once(ready(Err(closed_reason)))),
    })
}

pub fn restarted_after_end<StartInputs, Inner>(
    inputs: StartInputs,
    mut start: impl FnMut(StartInputs) -> Inner + Send + 'static,
) -> impl Stream<Item = Inner::Item> + Send + 'static
where
    StartInputs: Clone + Send + 'static,
    Inner: Stream + Send + 'static,
    Inner::Item: Send,
{
    stream::iter(0_u64..)
        .then(move |finished_runs| async move {
            if finished_runs > 0 {
                tracing::debug!(finished_runs, "source restarted after its stream ended");
                yield_now().await;
            }
        })
        .flat_map(move |()| start(inputs.clone()))
}

pub fn debounced<TriggerFailure: Send + 'static>(
    triggers: impl Stream<Item = Result<(), TriggerFailure>> + Send + 'static,
    burst_gap: Duration,
) -> impl Stream<Item = Result<(), TriggerFailure>> + Send + 'static {
    stream::unfold(
        (
            Box::pin(triggers),
            VecDeque::new(),
            TokioClockInstant::now(),
        ),
        move |(mut triggers, mut held_failures, quiet_until)| async move {
            if let Some(held_failure) = held_failures.pop_front() {
                return Some((Err(held_failure), (triggers, held_failures, quiet_until)));
            }
            sleep_until(quiet_until).await;
            let first_trigger = triggers.next().await?;
            while let Some(Some(burst_trigger)) = triggers.next().now_or_never() {
                if let Err(burst_failure) = burst_trigger {
                    held_failures.push_back(burst_failure);
                }
            }
            Some((
                first_trigger,
                (
                    triggers,
                    held_failures,
                    TokioClockInstant::now() + burst_gap,
                ),
            ))
        },
    )
}

pub fn push_loop<Pushed: PushedSource>(
    inputs: Pushed::SourceInputs,
) -> impl Stream<Item = Result<Pushed, Pushed::SourceError>> + Send + 'static {
    restarted_after_end(inputs, |inputs| {
        gated::<Pushed, _>(inputs, Pushed::pushed_values)
    })
}

pub fn read_once_loop<ReadOnce: ReadOnceSource>(
    inputs: ReadOnce::SourceInputs,
) -> impl Stream<Item = Result<ReadOnce, ReadOnce::SourceError>> + Send + 'static {
    gated::<ReadOnce, _>(inputs, |inputs| {
        stream::once(async move { ReadOnce::read_once(&inputs).await })
    })
}

impl From<ChangeWatchFailure> for SourcePresence {
    fn from(_failure: ChangeWatchFailure) -> Self {
        SourcePresence::Present
    }
}
