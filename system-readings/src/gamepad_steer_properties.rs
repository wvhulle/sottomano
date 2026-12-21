use futures::{Stream, StreamExt, TryFutureExt, stream::FusedStream};
use gamepad_steer_proxy::{
    compositor_custody::CompositorControllers,
    connected_controllers::{ConnectedControllers, DeviceDiscovery},
    gamepad_bindings::GamepadBindingsConfig,
    radio_band_sharing::RadioSurroundings,
    steer_bus::{GamepadSteer1Proxy, STEER_BUS_NAME, SteerFollowError, caching_steer_proxy},
    steer_updates::{
        followed_bindings, followed_compositor_controllers, followed_controllers,
        followed_discovery, followed_radio_surroundings,
    },
};

use crate::{
    PushedSource, Source,
    backing_service_availability::AvailabilityStreams,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
};

impl From<SteerFollowError> for BusReadError {
    fn from(follow_error: SteerFollowError) -> Self {
        match follow_error {
            SteerFollowError::Bus(bus_error) => BusReadError::from(bus_error),
            SteerFollowError::Decoding(decoding_error) => {
                BusReadError::UnexpectedReply(format!("gamepad-steer property: {decoding_error}"))
            }
        }
    }
}

fn steer_property_values<Value, Followed, Following>(
    session_bus: SessionBus,
    follow: impl Fn(GamepadSteer1Proxy<'static>) -> Following + Clone + Send + Sync + 'static,
) -> impl Stream<Item = Result<Value, BusReadError>> + Send + 'static
where
    Value: Send + 'static,
    Following: Future<Output = Followed> + Send + 'static,
    Followed: Stream<Item = Result<Value, SteerFollowError>> + Send + 'static,
{
    let session = session_bus.connection;
    name_owned(session.clone(), STEER_BUS_NAME).while_available(
        move || {
            let session = session.clone();
            let follow = follow.clone();
            async move {
                let proxy = caching_steer_proxy(&session).await?;
                Ok::<_, BusReadError>(
                    follow(proxy)
                        .await
                        .map(|followed| followed.map_err(BusReadError::from)),
                )
            }
            .try_flatten_stream()
        },
        || Err(BusReadError::Absent),
    )
}

impl Source for ConnectedControllers {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Gamepads";
}

impl PushedSource for ConnectedControllers {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        steer_property_values(session_bus, |proxy| async move {
            followed_controllers(&proxy).await
        })
        .fuse()
    }
}

impl Source for GamepadBindingsConfig {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Gamepad bindings";
}

impl PushedSource for GamepadBindingsConfig {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        steer_property_values(session_bus, |proxy| async move {
            followed_bindings(&proxy).await
        })
        .fuse()
    }
}

impl Source for CompositorControllers {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Compositor controllers";
}

impl PushedSource for CompositorControllers {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        steer_property_values(session_bus, |proxy| async move {
            followed_compositor_controllers(&proxy).await
        })
        .fuse()
    }
}

impl Source for DeviceDiscovery {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Gamepad discovery";
}

impl PushedSource for DeviceDiscovery {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        steer_property_values(session_bus, |proxy| async move {
            followed_discovery(&proxy).await
        })
        .fuse()
    }
}

impl Source for RadioSurroundings {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Gamepad radio surroundings";
}

impl PushedSource for RadioSurroundings {
    fn pushed_values(
        session_bus: SessionBus,
    ) -> impl FusedStream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        steer_property_values(session_bus, |proxy| async move {
            followed_radio_surroundings(&proxy).await
        })
        .fuse()
    }
}
