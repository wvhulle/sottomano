pub mod huggingface_model_card;
pub mod notulist_dbus_dictation;
pub mod notulist_dbus_engine;
pub mod notulist_dbus_interface_mismatch;
pub mod notulist_dbus_output_problems;
pub mod notulist_dbus_pipeline_activity;

use futures::{Stream, StreamExt, TryFutureExt, stream};
use futures_rx::RxExt;
use notulist_dictation_proxy::{
    DICTATION_BUS_NAME, Dictation6Proxy, DictationInterfaceOffer, DictationIntrospectionError,
    dictation_interface_offer,
};

use crate::{
    Source,
    backing_service_availability::{Availability, AvailabilityStreams},
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
};

impl From<DictationIntrospectionError> for BusReadError {
    fn from(introspection_error: DictationIntrospectionError) -> Self {
        match introspection_error {
            DictationIntrospectionError::Bus(bus_error) => Self::from(bus_error),
            DictationIntrospectionError::IntrospectionRefused(refusal) => Self::from(refusal),
            DictationIntrospectionError::MalformedXml(parse_error) => Self::UnexpectedReply(
                format!("{DICTATION_BUS_NAME}: introspection: {parse_error}"),
            ),
        }
    }
}

enum NotulistInterfaces {
    NotRunning,
    Offered(DictationInterfaceOffer),
    Unreadable,
}

fn notulist_interface_offers(
    session: zbus::Connection,
) -> impl Stream<Item = NotulistInterfaces> + Send {
    name_owned(session.clone(), DICTATION_BUS_NAME).switch_map(move |owner_availability| {
        let session = session.clone();
        stream::once(async move {
            match owner_availability {
                Availability::Available => match dictation_interface_offer(&session).await {
                    Ok(offer) => NotulistInterfaces::Offered(offer),
                    Err(introspection_error) => {
                        tracing::warn!(
                            error = %BusReadError::from(introspection_error),
                            "could not introspect notulist"
                        );
                        NotulistInterfaces::Unreadable
                    }
                },
                Availability::Unavailable => NotulistInterfaces::NotRunning,
            }
        })
    })
}

fn notulist_followed_deliveries<S, Value, Followed, FollowedValues>(
    session_bus: SessionBus,
    follow: impl Fn(Dictation6Proxy<'static>) -> Followed + Clone + Send + Sync + 'static,
    snapshot_of: fn(Value) -> S,
) -> impl Stream<Item = Result<S, S::SourceError>> + Send
where
    S: Source<SourceError = BusReadError> + PartialEq,
    Followed: Future<Output = zbus::Result<FollowedValues>> + Send,
    FollowedValues: Stream<Item = zbus::Result<Value>> + Send,
    Value: 'static,
{
    let session = session_bus.connection;
    notulist_interface_offers(session.clone())
        .map(|offer| match offer {
            NotulistInterfaces::Offered(DictationInterfaceOffer::ExpectedVersionOffered)
            | NotulistInterfaces::Unreadable => Availability::Available,
            NotulistInterfaces::Offered(DictationInterfaceOffer::OtherVersionsOffered {
                ..
            })
            | NotulistInterfaces::NotRunning => Availability::Unavailable,
        })
        .while_available(
            move || {
                let session = session.clone();
                let follow = follow.clone();
                async move {
                    let proxy = Dictation6Proxy::new(&session).await?;
                    follow(proxy).await
                }
                .err_into::<BusReadError>()
                .map_ok(move |values| {
                    values.map(move |value| value.map(snapshot_of).map_err(BusReadError::from))
                })
                .try_flatten_stream()
            },
            || Err(BusReadError::Absent),
        )
}
