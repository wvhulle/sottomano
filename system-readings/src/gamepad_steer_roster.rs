use futures::{Stream, StreamExt, TryFutureExt};
use gamepad_steer_client::{
    gamepad_roster::GamepadRoster,
    steer_bus::{RosterFollowError, STEER_BUS_NAME, followed_rosters},
};

use crate::{
    PushedSource, Source,
    backing_service_availability::AvailabilityStreams,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
};

impl From<RosterFollowError> for BusReadError {
    fn from(follow_error: RosterFollowError) -> Self {
        match follow_error {
            RosterFollowError::Bus(bus_error) => BusReadError::from(bus_error),
            RosterFollowError::Decoding(decoding_error) => {
                BusReadError::UnexpectedReply(format!("gamepad-steer roster at {decoding_error}"))
            }
        }
    }
}

impl Source for GamepadRoster {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Gamepads";
}

impl PushedSource for GamepadRoster {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        let session = session_bus.connection;
        name_owned(session.clone(), STEER_BUS_NAME).while_available(
            move || {
                let session = session.clone();
                async move {
                    let rosters = followed_rosters(&session).await?;
                    Ok::<_, BusReadError>(rosters.map(|roster| roster.map_err(BusReadError::from)))
                }
                .try_flatten_stream()
            },
            || Err(BusReadError::Absent),
        )
    }
}
