use std::ops::RangeInclusive;

use futures::{Stream, TryStreamExt};
use uom::si::{f64::ThermodynamicTemperature, thermodynamic_temperature};
use zbus::{Connection, proxy, proxy::CacheProperties};

use crate::{
    SnapshotFetch, SnapshotSource,
    backing_service_availability::AvailabilityStreams,
    delivery_cadence_drivers::{ChangeTriggerStreams, DeliveryCadence, live_push_deliveries},
    system_protocol_clients::{
        dbus_change_signals::{change_triggers, properties_changed_rule},
        dbus_desktop_buses::{BusReadError, SessionBus, name_owned},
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

impl SnapshotSource for ColorTemperature {
    type Error = BusReadError;
    type StreamInputs = SessionBus;

    const NAME: &'static str = "Screen dimming";

    fn snapshot_stream(session_bus: SessionBus) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        name_owned(session_bus.connection.clone(), RELAY_SERVICE).while_available(
            move || {
                let session_bus = session_bus.clone();
                live_push_deliveries(session_bus, relay_changes)
            },
            || Err(BusReadError::Absent),
        )
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::LivePush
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
