pub mod huggingface_model_card;
pub mod notulist_dbus_dictation;
pub mod notulist_dbus_engine;
pub mod notulist_dbus_interface_mismatch;
pub mod notulist_dbus_output_problems;
pub mod notulist_dbus_pipeline_activity;

use futures::{Stream, StreamExt, stream};
use futures_rx::RxExt;
use notulist_client::{DICTATION_BUS_NAME, DICTATION_INTERFACE, DICTATION_OBJECT_PATH};

use crate::{
    SnapshotDelivery, SnapshotSource,
    backing_service_availability::{Availability, AvailabilityStreams},
    system_protocol_clients::dbus_desktop_buses::{
        BusReadError, InterfaceOffer, SessionBus, introspected_interface_offer, name_owned,
    },
};

fn notulist_interface_offers(
    session: zbus::Connection,
) -> impl Stream<Item = Option<Result<InterfaceOffer, BusReadError>>> + Send {
    name_owned(session.clone(), DICTATION_BUS_NAME).switch_map(move |owner_availability| {
        let session = session.clone();
        stream::once(async move {
            match owner_availability {
                Availability::Available => Some(
                    introspected_interface_offer(
                        &session,
                        DICTATION_BUS_NAME,
                        DICTATION_OBJECT_PATH,
                        DICTATION_INTERFACE,
                    )
                    .await,
                ),
                Availability::Unavailable => None,
            }
        })
    })
}

fn notulist_followed_deliveries<S, Value, Followed, FollowedValues>(
    session_bus: SessionBus,
    follow: impl Fn(zbus::Connection) -> Followed + Clone + Send + 'static,
    snapshot_of: fn(Value) -> S,
) -> impl Stream<Item = SnapshotDelivery<S>> + Send
where
    S: SnapshotSource<Error = BusReadError> + PartialEq,
    Followed: Future<Output = zbus::Result<FollowedValues>> + Send,
    FollowedValues: Stream<Item = zbus::Result<Value>> + Send,
    Value: 'static,
{
    let session = session_bus.connection;
    notulist_interface_offers(session.clone())
        .map(|offer| match offer {
            Some(Ok(InterfaceOffer::ExpectedInterfaceOffered) | Err(_)) => Availability::Available,
            Some(Ok(InterfaceOffer::OtherVersionsOffered { .. })) | None => {
                Availability::Unavailable
            }
        })
        .while_available(
            move || {
                let follow = follow.clone();
                SnapshotDelivery::live_push_deliveries(session.clone(), move |session| {
                    let followed = follow(session);
                    async move { Ok(followed.await?.map(move |value| Ok(snapshot_of(value?)))) }
                })
                .map(SnapshotDelivery::unavailable_when_absent)
            },
            || SnapshotDelivery::SourceUnavailable,
        )
}
