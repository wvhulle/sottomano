use std::time::Duration;

use chrono::{DateTime, Utc};
use futures::Stream;
use serde::{Deserialize, Deserializer, de::Error as DeserializeError};
use situo_client::GeoCoordinates;
use uom::si::{
    f64::{Ratio, ThermodynamicTemperature},
    thermodynamic_temperature::degree_celsius,
};

use super::Error;
pub use super::wmo_weather_codes::{
    Daylight, Intensity, SkyCondition, SkyWetness, WeatherCondition,
};
use crate::{
    DerivedSource, SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::{HttpJsonClient, deserialize_percent_ratio},
    },
};

const TEMPERATURE_POLLING: PeriodicPolling = PeriodicPolling::every(Duration::from_secs(300));

fn unix_instant<E: DeserializeError>(seconds: i64) -> Result<DateTime<Utc>, E> {
    DateTime::from_timestamp(seconds, 0).ok_or_else(|| E::custom("timestamp out of range"))
}

pub(super) fn open_meteo_time<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<DateTime<Utc>, D::Error> {
    unix_instant(i64::deserialize(deserializer)?)
}

pub(super) fn open_meteo_times<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<DateTime<Utc>>, D::Error> {
    Vec::<i64>::deserialize(deserializer)?
        .into_iter()
        .map(unix_instant)
        .collect()
}

fn celsius<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<ThermodynamicTemperature, D::Error> {
    Ok(ThermodynamicTemperature::new::<degree_celsius>(
        f64::deserialize(deserializer)?,
    ))
}

fn celsius_series<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ThermodynamicTemperature>, D::Error> {
    Ok(Vec::<f64>::deserialize(deserializer)?
        .into_iter()
        .map(ThermodynamicTemperature::new::<degree_celsius>)
        .collect())
}

#[derive(Deserialize)]
struct TemperatureForecast {
    current: CurrentTemperature,
    daily: DailyTemperature,
    hourly: HourlyTemperatures,
}

#[derive(Deserialize)]
struct CurrentTemperature {
    #[serde(deserialize_with = "open_meteo_time")]
    time: DateTime<Utc>,
    #[serde(deserialize_with = "celsius")]
    temperature_2m: ThermodynamicTemperature,
    #[serde(deserialize_with = "celsius")]
    apparent_temperature: ThermodynamicTemperature,
    #[serde(deserialize_with = "deserialize_percent_ratio")]
    relative_humidity_2m: Ratio,
    weather_code: i64,
    is_day: Daylight,
}

#[derive(Deserialize)]
struct DailyTemperature {
    #[serde(deserialize_with = "celsius_series")]
    temperature_2m_max: Vec<ThermodynamicTemperature>,
    #[serde(deserialize_with = "celsius_series")]
    temperature_2m_min: Vec<ThermodynamicTemperature>,
}

#[derive(Deserialize)]
struct HourlyTemperatures {
    #[serde(deserialize_with = "open_meteo_times")]
    time: Vec<DateTime<Utc>>,
    #[serde(deserialize_with = "celsius_series")]
    temperature_2m: Vec<ThermodynamicTemperature>,
    weather_code: Vec<i64>,
    is_day: Vec<Daylight>,
}

impl HourlyTemperatures {
    fn split_at(self, now: DateTime<Utc>) -> HourlyForecast {
        let (earlier, later) = self
            .time
            .into_iter()
            .zip(self.temperature_2m)
            .zip(self.weather_code)
            .zip(self.is_day)
            .map(|(((time, temp), code), daylight)| {
                let condition = SkyCondition::from(code);
                if let SkyCondition::UnrecognizedCode(unknown_code) = condition {
                    tracing::warn!(
                        "weather: hourly weather code {unknown_code} at {time} is unknown"
                    );
                }
                HourlyTemperature {
                    time,
                    temp,
                    condition,
                    daylight,
                }
            })
            .partition(|entry| entry.time <= now);
        HourlyForecast { earlier, later }
    }
}

fn today(values: &[ThermodynamicTemperature]) -> Result<ThermodynamicTemperature, Error> {
    values.first().copied().ok_or(Error::Malformed)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Temperature {
    pub condition: SkyCondition,
    pub daylight: Daylight,
    pub temp: ThermodynamicTemperature,
    pub feels: ThermodynamicTemperature,
    pub temp_min: ThermodynamicTemperature,
    pub temp_max: ThermodynamicTemperature,
    pub humidity: Ratio,
    pub hourly: HourlyForecast,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HourlyForecast {
    pub earlier: Vec<HourlyTemperature>,
    pub later: Vec<HourlyTemperature>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HourlyTemperature {
    pub time: DateTime<Utc>,
    pub temp: ThermodynamicTemperature,
    pub condition: SkyCondition,
    pub daylight: Daylight,
}

impl DerivedSource for HourlyForecast {
    type Base = Temperature;

    const NAME: &'static str = "Hourly temperature";

    fn derive(temperature: &Temperature) -> Self {
        temperature.hourly.clone()
    }
}

impl SnapshotSource for Temperature {
    type Error = Error;
    type StreamInputs = OnBus<SystemBus, GeoCoordinates>;

    const NAME: &'static str = "Temperature forecast";

    fn snapshot_stream(
        OnBus {
            bus: system_bus,
            inputs,
        }: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        let http_client = HttpJsonClient::default();
        internet_connectivity_gate::while_online(system_bus, move || {
            let http_client = http_client.clone();
            TEMPERATURE_POLLING.poll_deliveries(move || {
                let http_client = http_client.clone();
                async move { Self::poll(&http_client, inputs).await }
            })
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(TEMPERATURE_POLLING)
    }
}

impl Temperature {
    async fn poll(http_client: &HttpJsonClient, here: GeoCoordinates) -> Result<Self, Error> {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day,relative_humidity_2m,apparent_temperature&daily=temperature_2m_max,temperature_2m_min&hourly=temperature_2m,weather_code,is_day&forecast_days=2&past_hours=6&forecast_hours=12&timezone=auto&timeformat=unixtime",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let forecast: TemperatureForecast = http_client.get_json(&url, &[]).await?;
        let current_condition = SkyCondition::from(forecast.current.weather_code);
        if let SkyCondition::UnrecognizedCode(unknown_code) = current_condition {
            tracing::warn!("weather: current weather code {unknown_code} is unknown");
        }
        Ok(Temperature {
            condition: current_condition,
            daylight: forecast.current.is_day,
            temp: forecast.current.temperature_2m,
            feels: forecast.current.apparent_temperature,
            temp_min: today(&forecast.daily.temperature_2m_min)?,
            temp_max: today(&forecast.daily.temperature_2m_max)?,
            humidity: forecast.current.relative_humidity_2m,
            hourly: forecast.hourly.split_at(forecast.current.time),
        })
    }
}
