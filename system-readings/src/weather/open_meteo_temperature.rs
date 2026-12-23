use std::time::Duration;

use chrono::{DateTime, Utc};
use futures::{Stream, StreamExt};
use serde::{Deserialize, Deserializer, de::Error as DeserializeError};
use situo_location_proxy::GeoCoordinates;
use uom::si::{
    f64::{Ratio, ThermodynamicTemperature},
    thermodynamic_temperature::degree_celsius,
};

use super::Error;
pub use super::wmo_weather_codes::{
    Daylight, Intensity, SkyCondition, SkyWetness, WeatherCondition,
};
use crate::{
    PolledSource, ReadCadence, Source,
    network_connectivity::internet_connectivity_gate,
    source_loops::poll_loop,
    system_protocol_clients::{
        dbus_desktop_buses::SystemBus,
        http_json_client::{HttpJsonClient, deserialize_percent_ratio},
    },
};

const TEMPERATURE_POLLING: Duration = Duration::from_secs(300);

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
                    tracing::warn!(%unknown_code, %time, "weather: hourly weather code is unknown");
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

impl From<&Temperature> for HourlyForecast {
    fn from(temperature: &Temperature) -> Self {
        temperature.hourly.clone()
    }
}

#[derive(Debug, Clone, Hash)]
pub struct OutdoorTemperatureSource {
    pub system_bus: SystemBus,
    pub geo_coordinates: GeoCoordinates,
}

impl Source for OutdoorTemperatureSource {
    type Value = Temperature;
    type SourceError = Error;

    const NAME: &'static str = "Temperature forecast";

    fn gate(&self) -> impl Stream<Item = Result<(), Self::SourceError>> + Send + 'static + use<> {
        internet_connectivity_gate::online_gate(self.system_bus.clone())
            .map(|access| access.map_err(Self::SourceError::from))
    }

    fn read_values(
        self,
    ) -> impl Stream<Item = Result<Self::Value, Self::SourceError>> + Send + 'static {
        poll_loop(self)
    }

    fn read_cadence(_value: &Self::Value) -> ReadCadence {
        ReadCadence::Polled {
            period: Self::POLL_PERIOD,
        }
    }
}

impl PolledSource for OutdoorTemperatureSource {
    const POLL_PERIOD: Duration = TEMPERATURE_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        &self,
        http_client: &mut HttpJsonClient,
    ) -> Result<Temperature, Self::SourceError> {
        let here = self.geo_coordinates;
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=temperature_2m,weather_code,is_day,relative_humidity_2m,apparent_temperature&daily=temperature_2m_max,temperature_2m_min&hourly=temperature_2m,weather_code,is_day&forecast_days=2&past_hours=6&forecast_hours=12&timezone=auto&timeformat=unixtime",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let forecast: TemperatureForecast = http_client.get_json(&url, &[]).await?;
        let current_condition = SkyCondition::from(forecast.current.weather_code);
        if let SkyCondition::UnrecognizedCode(unknown_code) = current_condition {
            tracing::warn!(%unknown_code, "weather: current weather code is unknown");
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
