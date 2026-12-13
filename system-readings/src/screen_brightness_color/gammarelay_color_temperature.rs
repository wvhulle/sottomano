use std::ops::RangeInclusive;

use futures::{Stream, StreamExt};
use uom::si::{f64::ThermodynamicTemperature, thermodynamic_temperature};
use zbus::{Connection, proxy, proxy::CacheProperties};

use crate::{
    PushedSource, Source,
    backing_service_availability::Availability,
    source_loops::ChangeTriggerStreams,
    system_protocol_clients::{
        dbus_change_signals::{change_triggers, properties_changed_rule},
        dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
        peer_subscription::subscribed,
    },
};

const RELAY_SERVICE: &str = "rs.wl-gammarelay";
const RELAY_INTERFACE: &str = "rs.wl.gammarelay";

#[proxy(
    interface = "rs.wl.gammarelay",
    default_service = "rs.wl-gammarelay",
    default_path = "/",
    gen_blocking = false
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

impl Source for ColorTemperature {
    type SourceError = BusReadError;
    type SourceInputs = SessionBus;

    const NAME: &'static str = "Screen dimming";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        let session_bus: SessionBus = inputs.clone();
        name_owned(session_bus.connection.clone(), RELAY_SERVICE).map(|availability| {
            match availability {
                Availability::Available => Ok(()),
                Availability::Unavailable => Err(BusReadError::Absent),
            }
        })
    }
}

impl PushedSource for ColorTemperature {
    fn pushed_values(
        inputs: Self::SourceInputs,
    ) -> impl Stream<Item = Result<Self, Self::SourceError>> + Send + 'static {
        let session_bus: SessionBus = inputs;
        let session_bus = session_bus.clone();
        subscribed(session_bus, relay_changes)
    }
}

async fn relay_changes(
    session_bus: SessionBus,
) -> Result<impl Stream<Item = Result<ColorTemperature, BusReadError>> + Send, BusReadError> {
    let relay = GammaRelayProxy::builder(&session_bus.connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await?;
    let changes = change_triggers(
        &session_bus.connection,
        [properties_changed_rule(RELAY_SERVICE, RELAY_INTERFACE)?],
    )
    .await?;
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

pub async fn session_gamma_relay() -> zbus::Result<GammaRelayProxy<'static>> {
    GammaRelayProxy::builder(&Connection::session().await?)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}
