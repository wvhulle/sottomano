use std::time::Duration;

use futures::Stream;
use tokio::time::Instant as TokioClockInstant;

use super::{CarriedRead, ChangeTriggerStreams, FailureReread, RereadSchedule, SamplingNeed};
use crate::{PushPolledSource, ReadCadence};

struct PollCarry<Carrier, State> {
    source: Carrier,
    poll_state: State,
}

pub fn push_poll_loop<PushPolled: PushPolledSource>(
    source: PushPolled,
) -> impl Stream<Item = Result<PushPolled::Value, PushPolled::SourceError>> + Send + 'static {
    let failure_reread = source.failure_reread();
    source
        .change_triggers()
        .paced_rereads_carrying::<_, PushPolled::Value, PushPolled::SourceError, _>(
            Duration::ZERO,
            PollCarry {
                source,
                poll_state: PushPolled::PollState::default(),
            },
            |mut carry| async move {
                let outcome = carry.source.poll(&mut carry.poll_state).await;
                CarriedRead {
                    carried_state: carry,
                    read_outcome: outcome,
                }
            },
            move |outcome: &Result<PushPolled::Value, PushPolled::SourceError>| {
                let wait = match (outcome, failure_reread) {
                    (Ok(value), _) => match PushPolled::sampling_need(value) {
                        SamplingNeed::Settled => return RereadSchedule::WaitForTrigger,
                        SamplingNeed::KeepSampling => PushPolled::poll_period(value),
                    },
                    (Err(_), FailureReread::OnTrigger) => {
                        return RereadSchedule::WaitForTrigger;
                    }
                    (Err(_), FailureReread::AfterPeriod(period)) => period,
                };
                RereadSchedule::RecheckAt(TokioClockInstant::now().into_std() + wait)
            },
        )
}

pub fn push_poll_cadence<PushPolled: PushPolledSource>(value: &PushPolled::Value) -> ReadCadence {
    match PushPolled::sampling_need(value) {
        SamplingNeed::Settled => ReadCadence::Pushed,
        SamplingNeed::KeepSampling => ReadCadence::PushedAndPolled {
            period: PushPolled::poll_period(value),
        },
    }
}
