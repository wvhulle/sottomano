use std::time::Duration;

use futures::Stream;
use tokio::time::Instant as TokioClockInstant;

use super::{
    CarriedRead, ChangeTriggerStreams, FailureReread, RereadSchedule, SamplingNeed, gated,
};
use crate::PushPolledSource;

struct PollCarry<Carrier, State> {
    source: Carrier,
    poll_state: State,
}

pub fn push_poll_loop<PushPolled: PushPolledSource>(
    source: PushPolled,
) -> impl Stream<Item = Result<PushPolled::Value, PushPolled::SourceError>> + Send + 'static {
    gated(source, |source| {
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
    })
}
