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

#[derive(Debug, Clone, Hash)]
pub struct ConnectedControllersSource {
    pub session_bus: SessionBus,
}

impl Source for ConnectedControllersSource {
    type Value = ConnectedControllers;
    type SourceError = BusReadError;

    const NAME: &'static str = "Gamepads";
}

impl PushedSource for ConnectedControllersSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<ConnectedControllers, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        steer_property_values(session_bus, |proxy| async move {
            followed_controllers(&proxy).await
        })
        .fuse()
    }
}

#[derive(Debug, Clone, Hash)]
pub struct GamepadBindingsConfigSource {
    pub session_bus: SessionBus,
}

impl Source for GamepadBindingsConfigSource {
    type Value = GamepadBindingsConfig;
    type SourceError = BusReadError;

    const NAME: &'static str = "Gamepad bindings";
}

impl PushedSource for GamepadBindingsConfigSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<GamepadBindingsConfig, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        steer_property_values(session_bus, |proxy| async move {
            followed_bindings(&proxy).await
        })
        .fuse()
    }
}

#[derive(Debug, Clone, Hash)]
pub struct CompositorControllersSource {
    pub session_bus: SessionBus,
}

impl Source for CompositorControllersSource {
    type Value = CompositorControllers;
    type SourceError = BusReadError;

    const NAME: &'static str = "Compositor controllers";
}

impl PushedSource for CompositorControllersSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<CompositorControllers, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        steer_property_values(session_bus, |proxy| async move {
            followed_compositor_controllers(&proxy).await
        })
        .fuse()
    }
}

#[derive(Debug, Clone, Hash)]
pub struct DeviceDiscoverySource {
    pub session_bus: SessionBus,
}

impl Source for DeviceDiscoverySource {
    type Value = DeviceDiscovery;
    type SourceError = BusReadError;

    const NAME: &'static str = "Gamepad discovery";
}

impl PushedSource for DeviceDiscoverySource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<DeviceDiscovery, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        steer_property_values(session_bus, |proxy| async move {
            followed_discovery(&proxy).await
        })
        .fuse()
    }
}

#[derive(Debug, Clone, Hash)]
pub struct RadioSurroundingsSource {
    pub session_bus: SessionBus,
}

impl Source for RadioSurroundingsSource {
    type Value = RadioSurroundings;
    type SourceError = BusReadError;

    const NAME: &'static str = "Gamepad radio surroundings";
}

impl PushedSource for RadioSurroundingsSource {
    fn pushed_values(
        self,
    ) -> impl FusedStream<Item = Result<RadioSurroundings, Self::SourceError>> + Send + 'static
    {
        let session_bus = self.session_bus;
        steer_property_values(session_bus, |proxy| async move {
            followed_radio_surroundings(&proxy).await
        })
        .fuse()
    }
}
