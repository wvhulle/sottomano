use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use futures::{Stream, StreamExt};
use serde::Deserialize;
use situo_location_proxy::GeoCoordinates;
use uom::si::f64::Velocity;

use super::{
    Error,
    buienradar_rain::precipitation::millimeter_per_hour,
    open_meteo_temperature::{Daylight, WeatherCondition, open_meteo_time, open_meteo_times},
};
use crate::{
    PolledSource, ReadCadence, Source,
    network_connectivity::internet_connectivity_gate,
    source_loops::poll_loop,
    system_protocol_clients::{dbus_desktop_buses::SystemBus, http_json_client::HttpJsonClient},
};

const PRECIPITATION_MODEL_POLLING: Duration = Duration::from_mins(15);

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

#[derive(Debug, Clone, Hash)]
pub struct PrecipitationModelSource {
    pub system_bus: SystemBus,
    pub geo_coordinates: GeoCoordinates,
}

impl Source for PrecipitationModelSource {
    type Value = PrecipitationModel;
    type SourceError = Error;

    const NAME: &'static str = "Precipitation model";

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

impl PolledSource for PrecipitationModelSource {
    const POLL_PERIOD: Duration = PRECIPITATION_MODEL_POLLING;

    type PollState = HttpJsonClient;

    async fn poll(
        &self,
        http_client: &mut HttpJsonClient,
    ) -> Result<PrecipitationModel, Self::SourceError> {
        let here = self.geo_coordinates;
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&current=precipitation,weather_code,is_day&minutely_15=precipitation,weather_code,is_day&forecast_minutely_15=13&timezone=auto&timeformat=unixtime",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let response: ModelResponse = http_client.get_json(&url, &[]).await?;
        Ok(response.into())
    }
}
