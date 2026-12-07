use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use futures::Stream;
use serde::Deserialize;
use situo_client::GeoCoordinates;
use uom::si::f64::Velocity;

use super::{
    Error,
    buienradar_rain::precipitation::millimeter_per_hour,
    open_meteo_temperature::{Daylight, WeatherCondition, open_meteo_time, open_meteo_times},
};
use crate::{
    SnapshotFetch, SnapshotSource,
    delivery_cadence_drivers::{DeliveryCadence, PeriodicPolling},
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::HttpJsonClient,
    },
};

const PRECIPITATION_MODEL_POLLING: PeriodicPolling =
    PeriodicPolling::every(Duration::from_mins(15));

const QUARTER_HOUR: TimeDelta = TimeDelta::minutes(15);

const QUARTER_HOURS_PER_HOUR: f64 = 4.0;

#[derive(Debug, Clone, PartialEq)]
pub struct PrecipitationModel {
    pub current: ModelQuarterHour,
    pub quarters: Vec<ModelQuarterHour>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelQuarterHour {
    pub starts_at: DateTime<Utc>,
    pub intensity: Velocity,
    pub condition: WeatherCondition,
    pub daylight: Daylight,
}

impl ModelQuarterHour {
    fn ending_at(
        ends_at: DateTime<Utc>,
        millimeters_in_quarter: f64,
        condition: WeatherCondition,
        daylight: Daylight,
    ) -> Self {
        ModelQuarterHour {
            starts_at: ends_at - QUARTER_HOUR,
            intensity: Velocity::new::<millimeter_per_hour>(
                millimeters_in_quarter * QUARTER_HOURS_PER_HOUR,
            ),
            condition,
            daylight,
        }
    }
}

#[derive(Deserialize)]
struct ModelResponse {
    current: CurrentQuarterHour,
    minutely_15: QuarterHourSeries,
}

#[derive(Deserialize)]
struct CurrentQuarterHour {
    #[serde(deserialize_with = "open_meteo_time")]
    time: DateTime<Utc>,
    precipitation: f64,
    weather_code: WeatherCondition,
    is_day: Daylight,
}

#[derive(Deserialize)]
struct QuarterHourSeries {
    #[serde(deserialize_with = "open_meteo_times")]
    time: Vec<DateTime<Utc>>,
    precipitation: Vec<f64>,
    weather_code: Vec<WeatherCondition>,
    is_day: Vec<Daylight>,
}

impl From<ModelResponse> for PrecipitationModel {
    fn from(response: ModelResponse) -> Self {
        let current = response.current;
        let series = response.minutely_15;
        PrecipitationModel {
            current: ModelQuarterHour::ending_at(
                current.time,
                current.precipitation,
                current.weather_code,
                current.is_day,
            ),
            quarters: series
                .time
                .into_iter()
                .zip(series.precipitation)
                .zip(series.weather_code)
                .zip(series.is_day)
                .map(|(((ends_at, millimeters), condition), daylight)| {
                    ModelQuarterHour::ending_at(ends_at, millimeters, condition, daylight)
                })
                .collect(),
        }
    }
}

impl SnapshotSource for PrecipitationModel {
    type Error = Error;
    type StreamInputs = OnBus<SystemBus, GeoCoordinates>;

    const NAME: &'static str = "Precipitation model";

    fn snapshot_stream(
        OnBus {
            bus: system_bus,
            inputs,
        }: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotFetch<Self>> + Send {
        let http_client = HttpJsonClient::default();
        internet_connectivity_gate::while_online(system_bus, move || {
            let http_client = http_client.clone();
            PRECIPITATION_MODEL_POLLING.poll_deliveries(move || {
                let http_client = http_client.clone();
                async move { Self::poll(&http_client, inputs).await }
            })
        })
    }

    fn delivery_cadence(&self) -> DeliveryCadence {
        DeliveryCadence::PeriodicPolling(PRECIPITATION_MODEL_POLLING)
    }
}

impl PrecipitationModel {
    async fn poll(http_client: &HttpJsonClient, here: GeoCoordinates) -> Result<Self, Error> {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=precipitation,weather_code,is_day&minutely_15=precipitation,weather_code,is_day&forecast_minutely_15=13&timezone=auto&timeformat=unixtime",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let response: ModelResponse = http_client.get_json(&url, &[]).await?;
        Ok(response.into())
    }
}
