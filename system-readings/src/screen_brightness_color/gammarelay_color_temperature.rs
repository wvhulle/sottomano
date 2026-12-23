use std::ops::RangeInclusive;

use futures::{Stream, StreamExt, TryFutureExt, stream};
use uom::si::{f64::ThermodynamicTemperature, thermodynamic_temperature};
use zbus::{proxy, proxy::CacheProperties};

use crate::{
    ReadCadence, Source,
    backing_service_availability::Availability,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
};

const RELAY_SERVICE: &str = "rs.wl-gammarelay";

#[proxy(
    interface = "rs.wl.gammarelay",
    default_service = "rs.wl-gammarelay",
    default_path = "/"
)]
pub trait GammaRelay {
    #[zbus(property)]
    fn brightness(&self) -> zbus::Result<f64>;
    #[zbus(property)]
    fn set_brightness(&self, value: f64) -> zbus::Result<()>;
    #[zbus(property)]
    fn temperature(&self) -> zbus::Result<u16>;
    #[zbus(property)]
    fn set_temperature(&self, value: u16) -> zbus::Result<()>;
}

pub const TEMP_RANGE: RangeInclusive<u16> = 3000..=6500;

#[derive(Debug, Clone, PartialEq)]
pub struct ColorTemperature {
    pub brightness: i64,
    pub temperature: ThermodynamicTemperature,
}

#[derive(Debug, Clone, Hash)]
pub struct ColorTemperatureSource {
    pub session_bus: SessionBus,
}

impl Source for ColorTemperatureSource {
    type Value = ColorTemperature;
    type SourceError = BusReadError;

    const NAME: &'static str = "Screen dimming";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let session_bus = self.session_bus.clone();
        name_owned(session_bus.connection.clone(), RELAY_SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<ColorTemperature, Self::SourceError>> + Send + 'static {
        let session_bus = self.session_bus;
        let session_bus = session_bus.clone();
        relay_changes(session_bus).try_flatten_stream().fuse()
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Pushed
    }
}

async fn relay_changes(
    session_bus: SessionBus,
) -> Result<impl Stream<Item = Result<ColorTemperature, BusReadError>> + Send, BusReadError> {
    let relay = GammaRelayProxy::new(&session_bus.connection).await?;
    let changes = stream::select(
        relay.receive_brightness_changed().await.map(drop),
        relay.receive_temperature_changed().await.map(drop),
    )
    .map(Ok::<_, BusReadError>);
    Ok(changes.triggered_rereads(move || {
        let relay = relay.clone();
        async move { ColorTemperature::read(&relay).await }
    }))
}

impl ColorTemperature {
    async fn read(relay: &GammaRelayProxy<'_>) -> Result<Self, BusReadError> {
        let brightness = relay.brightness().await?;
        let temperature = relay.temperature().await?;
        #[allow(clippy::cast_possible_truncation)]
        Ok(ColorTemperature {
            brightness: (brightness * 100.0).round() as i64,
            temperature: ThermodynamicTemperature::new::<thermodynamic_temperature::kelvin>(
                f64::from(temperature),
            ),
        })
    }
}

pub async fn session_gamma_relay(
    session_bus: &SessionBus,
) -> zbus::Result<GammaRelayProxy<'static>> {
    GammaRelayProxy::builder(&session_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}
