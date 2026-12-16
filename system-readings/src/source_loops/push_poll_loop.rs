use std::time::Duration;

use futures::Stream;
use tokio::time::Instant as TokioClockInstant;

use super::{
    CarriedRead, ChangeTriggerStreams, FailureReread, RereadSchedule, SamplingNeed, gated,
    restarted_after_end,
};
use crate::PushPolledSource;

struct PollCarry<Inputs, State> {
    inputs: Inputs,
    poll_state: State,
}

pub fn push_poll_loop<PushPolled: PushPolledSource>(
    inputs: PushPolled::SourceInputs,
) -> impl Stream<Item = Result<PushPolled, PushPolled::SourceError>> + Send + 'static {
    restarted_after_end(inputs, |inputs| {
        gated::<PushPolled, _>(inputs, |inputs| {
            let failure_reread = PushPolled::failure_reread(&inputs);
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
                    let wait = match (outcome, failure_reread) {
                        (Ok(value), _) => match value.sampling_need() {
                            SamplingNeed::Settled => return RereadSchedule::WaitForTrigger,
                            SamplingNeed::KeepSampling => value.poll_period(),
                        },
                        (Err(_), FailureReread::OnTrigger) => {
                            return RereadSchedule::WaitForTrigger;
                        }
                        (Err(_), FailureReread::AfterPeriod(period)) => period,
                    };
                    RereadSchedule::RecheckAt(TokioClockInstant::now().into_std() + wait)
                },
            )
        })
    })
}
