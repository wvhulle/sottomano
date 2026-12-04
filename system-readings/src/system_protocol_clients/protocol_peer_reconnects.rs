use std::{
    future::Future,
    hash::{BuildHasher, Hasher, RandomState},
    time::Duration,
};

use futures::{Stream, StreamExt, stream};
use tokio::time::sleep;

const FIRST_RECONNECT_DELAY: Duration = Duration::from_secs(1);
const LONGEST_RECONNECT_DELAY: Duration = Duration::from_mins(5);
const LONGEST_DOUBLING_COUNT: u32 = 16;

fn unit_interval_jitter() -> f64 {
    let random_bits = RandomState::new().build_hasher().finish();
    (random_bits >> 11) as f64 / (1_u64 << 53) as f64
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct ReconnectBackoff {
    failures_since_delivery: u32,
}

impl ReconnectBackoff {
    fn next_delay(&mut self) -> Duration {
        let doubling_count = self.failures_since_delivery.min(LONGEST_DOUBLING_COUNT);
        self.failures_since_delivery = self
            .failures_since_delivery
            .checked_add(1)
            .expect("a peer fails fewer than u32::MAX times between deliveries");
        let unjittered_delay =
            (FIRST_RECONNECT_DELAY * (1 << doubling_count)).min(LONGEST_RECONNECT_DELAY);
        unjittered_delay
            .mul_f64(0.75 + unit_interval_jitter() * 0.5)
            .min(LONGEST_RECONNECT_DELAY)
    }

    fn delivered(&mut self) {
        self.failures_since_delivery = 0;
    }
}

enum SubscriptionPhase<ConnectedStream> {
    Connecting,
    Streaming(ConnectedStream),
    Reconnecting,
}

struct SubscriptionProgress<ConnectedStream, SubscribeFn> {
    phase: SubscriptionPhase<ConnectedStream>,
    backoff: ReconnectBackoff,
    subscribe: SubscribeFn,
}

pub fn subscribed<SubscribeInputs, ConnectedStream, SubscribeFuture, ItemValue, Failure>(
    subscribe_inputs: SubscribeInputs,
    mut subscribe: impl FnMut(SubscribeInputs) -> SubscribeFuture + Send,
) -> impl Stream<Item = Result<ItemValue, Failure>> + Send
where
    SubscribeInputs: Clone + Send,
    ConnectedStream: Stream<Item = Result<ItemValue, Failure>> + Send,
    SubscribeFuture: Future<Output = Result<ConnectedStream, Failure>> + Send,
    ItemValue: Send,
    Failure: Send,
{
    let subscribe_again = move || subscribe(subscribe_inputs.clone());
    stream::unfold(
        SubscriptionProgress {
            phase: SubscriptionPhase::Connecting,
            backoff: ReconnectBackoff::default(),
            subscribe: subscribe_again,
        },
        |mut progress| async move {
            loop {
                match progress.phase {
                    SubscriptionPhase::Connecting | SubscriptionPhase::Reconnecting => {
                        if matches!(progress.phase, SubscriptionPhase::Reconnecting) {
                            sleep(progress.backoff.next_delay()).await;
                        }
                        match (progress.subscribe)().await {
                            Ok(connected) => {
                                progress.phase = SubscriptionPhase::Streaming(Box::pin(connected));
                            }
                            Err(failure) => {
                                progress.phase = SubscriptionPhase::Reconnecting;
                                return Some((Err(failure), progress));
                            }
                        }
                    }
                    SubscriptionPhase::Streaming(mut connected) => {
                        match connected.as_mut().next().await {
                            Some(delivered) => {
                                progress.backoff.delivered();
                                progress.phase = SubscriptionPhase::Streaming(connected);
                                return Some((delivered, progress));
                            }
                            None => progress.phase = SubscriptionPhase::Reconnecting,
                        }
                    }
                }
            }
        },
    )
}
