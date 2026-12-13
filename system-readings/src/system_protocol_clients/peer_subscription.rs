use std::future::Future;

use futures::{Stream, TryFutureExt};

pub fn subscribed<SubscribeInputs, ConnectedStream, SubscribeFuture, ItemValue, Failure>(
    subscribe_inputs: SubscribeInputs,
    subscribe: impl FnOnce(SubscribeInputs) -> SubscribeFuture + Send,
) -> impl Stream<Item = Result<ItemValue, Failure>> + Send
where
    SubscribeInputs: Send,
    ConnectedStream: Stream<Item = Result<ItemValue, Failure>> + Send,
    SubscribeFuture: Future<Output = Result<ConnectedStream, Failure>> + Send,
    ItemValue: Send,
    Failure: Send,
{
    subscribe(subscribe_inputs).try_flatten_stream()
}
