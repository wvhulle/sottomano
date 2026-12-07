use std::future::Future;

use futures::{Stream, stream};

use crate::{
    SnapshotFetch, SnapshotSource, system_protocol_clients::protocol_peer_reconnects::subscribed,
};

pub fn live_push_deliveries<Source, ConnectInputs, ReadStream, ConnectFuture>(
    connect_inputs: ConnectInputs,
    connect: impl FnMut(ConnectInputs) -> ConnectFuture + Send,
) -> impl Stream<Item = SnapshotFetch<Source>> + Send
where
    Source: SnapshotSource,
    ConnectInputs: Clone + Send,
    ReadStream: Stream<Item = Result<Source, Source::Error>> + Send,
    ConnectFuture: Future<Output = Result<ReadStream, Source::Error>> + Send,
{
    subscribed(connect_inputs, connect)
}

pub fn single_read_deliveries<Source: SnapshotSource>(
    read: impl Future<Output = Result<Source, Source::Error>> + Send,
) -> impl Stream<Item = SnapshotFetch<Source>> + Send {
    stream::once(read)
}
