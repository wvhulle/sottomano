use std::time::Duration;

use chrono::{DateTime, Local};
use futures::{Stream, stream};
use tokio::time::sleep;

use super::gated;
use crate::{BackoffSource, PollAlignment, PolledSource};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaitAfterFailure {
    UntilNextTick,
    RetryDelay(Duration),
}

fn poll_loop_waiting<Polled: PolledSource>(
    inputs: Polled::SourceInputs,
    wait_after_failure: WaitAfterFailure,
) -> impl Stream<Item = Result<Polled, Polled::SourceError>> + Send + 'static {
    gated::<Polled, _>(inputs, move |inputs| {
        stream::unfold(
            (inputs, Polled::PollState::default(), Duration::ZERO),
            move |(inputs, mut poll_state, wait_before_read)| async move {
                sleep(wait_before_read).await;
                let outcome = Polled::poll(&inputs, &mut poll_state).await;
                let next_tick_wait = match Polled::POLL_ALIGNMENT {
                    PollAlignment::FromStart => Polled::POLL_PERIOD,
                    PollAlignment::WallClock => {
                        until_next_boundary(Local::now(), Polled::POLL_PERIOD)
                    }
                };
                let next_wait = match (&outcome, wait_after_failure) {
                    (Err(_), WaitAfterFailure::RetryDelay(retry_delay)) => retry_delay,
                    (Ok(_), _) | (Err(_), WaitAfterFailure::UntilNextTick) => next_tick_wait,
                };
                Some((outcome, (inputs, poll_state, next_wait)))
            },
        )
    })
}

pub fn poll_loop<Polled: PolledSource>(
    inputs: Polled::SourceInputs,
) -> impl Stream<Item = Result<Polled, Polled::SourceError>> + Send + 'static {
    poll_loop_waiting::<Polled>(inputs, WaitAfterFailure::UntilNextTick)
}

pub fn backoff_poll_loop<Polled: PolledSource + BackoffSource>(
    inputs: Polled::SourceInputs,
) -> impl Stream<Item = Result<Polled, Polled::SourceError>> + Send + 'static {
    poll_loop_waiting::<Polled>(inputs, WaitAfterFailure::RetryDelay(Polled::RETRY_DELAY))
}

fn until_next_boundary(now: DateTime<Local>, period: Duration) -> Duration {
    let period_nanos = period.as_nanos();
    if period_nanos == 0 {
        return Duration::ZERO;
    }
    let now_nanos = u128::try_from(
        now.timestamp_nanos_opt()
            .expect("the local clock is within the range chrono counts in nanoseconds"),
    )
    .expect("the local clock is after 1970");
    let nanos_until_boundary = period_nanos - now_nanos % period_nanos;
    Duration::from_nanos(
        u64::try_from(nanos_until_boundary)
            .expect("a poll period fits in 584 years of nanoseconds"),
    )
}
