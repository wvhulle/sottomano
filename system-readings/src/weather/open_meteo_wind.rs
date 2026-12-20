use std::time::Duration;

use futures::{Stream, StreamExt};
use serde::{Deserialize, Deserializer};
use situo_location_proxy::GeoCoordinates;
use uom::si::{
    angle::degree,
    f64::{Angle, Velocity},
    velocity::kilometer_per_hour,
};

use super::Error;
use crate::{
    PolledSource, Source,
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::HttpJsonClient,
    },
};

const WIND_POLLING: Duration = Duration::from_secs(300);

const BEAUFORT_LOWER_BOUNDS_KM_PER_H: [f64; 12] = [
    1.0, 6.0, 12.0, 20.0, 29.0, 39.0, 50.0, 62.0, 75.0, 89.0, 103.0, 118.0,
];

const COMPASS_POINTS: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

const COMPASS_SECTOR_DEGREES: f64 = 45.0;

fn kilometres_per_hour<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Velocity, D::Error> {
    Ok(Velocity::new::<kilometer_per_hour>(f64::deserialize(
        deserializer,
    )?))
}

fn compass_degrees<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Angle, D::Error> {
    Ok(Angle::new::<degree>(f64::deserialize(deserializer)?))
}

#[derive(Deserialize)]
struct WindForecast {
    current: Wind,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Wind {
    #[serde(rename = "wind_speed_10m", deserialize_with = "kilometres_per_hour")]
    pub speed: Velocity,
    #[serde(rename = "wind_gusts_10m", deserialize_with = "kilometres_per_hour")]
    pub gusts: Velocity,
    #[serde(rename = "wind_direction_10m", deserialize_with = "compass_degrees")]
    pub direction: Angle,
}

impl Wind {
    #[must_use]
    pub fn beaufort(&self) -> usize {
        BEAUFORT_LOWER_BOUNDS_KM_PER_H
            .iter()
            .take_while(|&&bound| self.speed >= Velocity::new::<kilometer_per_hour>(bound))
            .count()
    }

    #[must_use]
    pub fn compass_point(&self) -> &'static str {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let sector = (self.direction.get::<degree>().rem_euclid(360.0) / COMPASS_SECTOR_DEGREES)
            .round() as usize;
        COMPASS_POINTS[sector % COMPASS_POINTS.len()]
    }
}

impl Source for Wind {
    type SourceError = Error;
    type SourceInputs = OnBus<SystemBus, GeoCoordinates>;

    const NAME: &'static str = "Wind";

    fn gate(
        inputs: &Self::SourceInputs,
    ) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(inputs.bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }
}

impl PolledSource for Wind {
    const POLL_PERIOD: Duration = WIND_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        inputs: &Self::SourceInputs,
        http_client: &mut HttpJsonClient,
    ) -> Result<Self, Self::SourceError> {
        Self::poll(http_client, inputs.inputs).await
    }
}

impl Wind {
    async fn poll(http_client: &HttpJsonClient, here: GeoCoordinates) -> Result<Self, Error> {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=wind_speed_10m,wind_gusts_10m,wind_direction_10m&timezone=auto",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let forecast: WindForecast = http_client.get_json(&url, &[]).await?;
        Ok(forecast.current)
    }
}
