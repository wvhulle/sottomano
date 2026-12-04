use futures::{Stream, StreamExt, stream};
use futures_rx::RxExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Available,
    Unavailable,
}

pub trait AvailabilityStreams: Stream<Item = Availability> + Sized {
    fn while_available<InnerStream>(
        self,
        mut start: impl FnMut() -> InnerStream + Send,
        released: impl Fn() -> InnerStream::Item + Send,
    ) -> impl Stream<Item = InnerStream::Item> + Send
    where
        Self: Send,
        InnerStream: Stream + Send,
        InnerStream::Item: Send,
    {
        self.distinct_until_changed()
            .switch_map(move |availability| {
                let (released_items, started_inner) = match availability {
                    Availability::Available => (Vec::new(), vec![start()]),
                    Availability::Unavailable => (vec![released()], Vec::new()),
                };
                stream::iter(released_items).chain(stream::iter(started_inner).flatten())
            })
    }
}

impl<AvailabilityStream: Stream<Item = Availability>> AvailabilityStreams for AvailabilityStream {}
