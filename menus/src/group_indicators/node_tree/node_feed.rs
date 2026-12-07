use std::hash::Hash;

use iced::{Subscription, Task};
use sottomano_surfaces::background_runtime::background_work::{
    first_delivery, snapshot_subscription,
};
use sottomano_system_readings::{SnapshotDelivery, SnapshotSource};

use super::BusLink;

pub enum NodeFeed<Message> {
    Fed {
        subscription: Subscription<Message>,
        refresh: Task<Message>,
    },
    Unfed,
}

impl<Message: Send + 'static> NodeFeed<Message> {
    #[must_use]
    pub fn snapshot_feed<Source: SnapshotSource>(
        inputs: Source::StreamInputs,
        delivered: fn(SnapshotDelivery<Source>) -> Message,
    ) -> Self {
        NodeFeed::Fed {
            subscription: snapshot_subscription::<Source>(inputs.clone())
                .with(delivered)
                .map(|(delivered, delivery)| delivered(delivery)),
            refresh: first_delivery::<Source>(inputs).map(delivered),
        }
    }

    #[must_use]
    pub fn keyed<Source: SnapshotSource, Key: Clone + Hash + Send + Sync + 'static>(
        inputs: Source::StreamInputs,
        key: Key,
        delivered: fn(Key, SnapshotDelivery<Source>) -> Message,
    ) -> Self {
        let refreshed_key = key.clone();
        NodeFeed::Fed {
            subscription: snapshot_subscription::<Source>(inputs.clone())
                .with((key, delivered))
                .map(|((key, delivered), delivery)| delivered(key, delivery)),
            refresh: first_delivery::<Source>(inputs)
                .map(move |delivery| delivered(refreshed_key.clone(), delivery)),
        }
    }

    #[must_use]
    pub fn on_bus<Source: SnapshotSource, Bus: Clone>(
        link: &BusLink<Bus>,
        bus_inputs: fn(Bus, ()) -> Source::StreamInputs,
        delivered: fn(SnapshotDelivery<Source>) -> Message,
    ) -> Self {
        match link {
            BusLink::Connected(bus) => {
                Self::snapshot_feed::<Source>(bus_inputs(bus.clone(), ()), delivered)
            }
            BusLink::Disconnected => NodeFeed::Unfed,
        }
    }

    #[must_use]
    pub fn keyed_on_bus<
        Source: SnapshotSource,
        Bus: Clone,
        Key: Clone + Hash + Send + Sync + 'static,
    >(
        link: &BusLink<Bus>,
        key: Key,
        bus_inputs: fn(Bus, Key) -> Source::StreamInputs,
        delivered: fn(Key, SnapshotDelivery<Source>) -> Message,
    ) -> Self {
        match link {
            BusLink::Connected(bus) => {
                Self::keyed::<Source, Key>(bus_inputs(bus.clone(), key.clone()), key, delivered)
            }
            BusLink::Disconnected => NodeFeed::Unfed,
        }
    }

    pub fn subscription(self) -> Subscription<Message> {
        match self {
            NodeFeed::Fed { subscription, .. } => subscription,
            NodeFeed::Unfed => Subscription::none(),
        }
    }

    pub fn refresh(self) -> Task<Message> {
        match self {
            NodeFeed::Fed { refresh, .. } => refresh,
            NodeFeed::Unfed => Task::none(),
        }
    }

    pub fn map<Lifted: Send + 'static>(self, lift: fn(Message) -> Lifted) -> NodeFeed<Lifted> {
        match self {
            NodeFeed::Fed {
                subscription,
                refresh,
            } => NodeFeed::Fed {
                subscription: subscription.with(lift).map(|(lift, message)| lift(message)),
                refresh: refresh.map(lift),
            },
            NodeFeed::Unfed => NodeFeed::Unfed,
        }
    }
}
