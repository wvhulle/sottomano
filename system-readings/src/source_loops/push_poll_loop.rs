use std::time::Duration;

use futures::Stream;
use tokio::time::Instant as TokioClockInstant;

use super::{
    CarriedRead, ChangeTriggerStreams, RereadSchedule, SamplingNeed, gated, restarted_after_end,
};
use crate::{BackoffSource, PushPolledSource};

struct PollCarry<Inputs, State> {
    inputs: Inputs,
    poll_state: State,
}

fn push_poll_loop_waiting<PushPolled: PushPolledSource>(
    inputs: PushPolled::SourceInputs,
    retry_delay: Duration,
) -> impl Stream<Item = Result<PushPolled, PushPolled::SourceError>> + Send + 'static {
    restarted_after_end(inputs, retry_delay, move |inputs| {
        gated::<PushPolled, _>(inputs, move |inputs| {
            PushPolled::change_triggers(&inputs).paced_rereads_carrying::<PollCarry<
                PushPolled::SourceInputs,
                PushPolled::PollState,
            >, PushPolled, PushPolled::SourceError, _>(
                Duration::ZERO,
                PollCarry {
                    inputs,
                    poll_state: PushPolled::PollState::default(),
                },
                |mut carry| async move {
                    let outcome = PushPolled::poll(&carry.inputs, &mut carry.poll_state).await;
                    CarriedRead {
                        carried_state: carry,
                        read_outcome: outcome,
                    }
                },
                move |outcome: &Result<PushPolled, PushPolled::SourceError>| {
                    let wait = match outcome {
                        Ok(value) => match value.sampling_need() {
                            SamplingNeed::Settled => return RereadSchedule::WaitForTrigger,
                            SamplingNeed::KeepSampling => value.poll_period(),
                        },
                        Err(_) => retry_delay,
                    };
                    RereadSchedule::RecheckAt(TokioClockInstant::now().into_std() + wait)
                },
            )
        })
    })
}

pub fn push_poll_loop<PushPolled: PushPolledSource>(
    inputs: PushPolled::SourceInputs,
) -> impl Stream<Item = Result<PushPolled, PushPolled::SourceError>> + Send + 'static {
    push_poll_loop_waiting::<PushPolled>(inputs, Duration::ZERO)
}

pub fn backoff_push_poll_loop<PushPolled: PushPolledSource + BackoffSource>(
    inputs: PushPolled::SourceInputs,
) -> impl Stream<Item = Result<PushPolled, PushPolled::SourceError>> + Send + 'static {
    push_poll_loop_waiting::<PushPolled>(inputs, PushPolled::RETRY_DELAY)
}
