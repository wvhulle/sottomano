use std::time::Duration;

use chrono::{DateTime, Local, NaiveDateTime};
use futures::{Stream, StreamExt};
use serde::Deserialize;
use situo_client::GeoCoordinates;
use uom::si::f64::Velocity;

use super::Error;
use crate::{
    SnapshotDelivery, SnapshotSource,
    delivery_cadence_drivers::PeriodicPolling,
    network_connectivity::internet_connectivity_gate,
    system_protocol_clients::{
        dbus_desktop_buses::{OnBus, SystemBus},
        http_json_client::{self, HttpJsonClient},
    },
};

pub mod precipitation {
    use uom::{
        Conversion,
        si::{Unit, velocity},
    };

    #[allow(non_camel_case_types)]
    #[derive(Clone, Copy, Debug, Hash)]
    pub struct millimeter_per_hour;

    impl Unit for millimeter_per_hour {
        fn abbreviation() -> &'static str {
            "mm/h"
        }

        fn singular() -> &'static str {
            "millimeter per hour"
        }

        fn plural() -> &'static str {
            "millimeters per hour"
        }
    }

    impl velocity::Unit for millimeter_per_hour {}

    impl Conversion<f64> for millimeter_per_hour {
        type T = f64;

        fn coefficient() -> f64 {
            1.0 / 3_600_000.0
        }
    }

    impl velocity::Conversion<f64> for millimeter_per_hour {}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rain {
    pub intensity: Velocity,
    pub peak: Downpour,
    pub outlook: RainOutlook,
    pub forecast: Vec<Downpour>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Downpour {
    pub intensity: Velocity,
    pub at: DateTime<Local>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RainOutlook {
    Dry,
    StartsAt(DateTime<Local>),
    StopsAt(DateTime<Local>),
    OutlastsForecastUntil(DateTime<Local>),
}

impl From<&[Downpour]> for RainOutlook {
    fn from(forecast: &[Downpour]) -> Self {
        Self::rain_above_threshold(forecast, Velocity::default())
    }
}

impl RainOutlook {
    #[must_use]
    pub fn rain_above_threshold(forecast: &[Downpour], threshold: Velocity) -> Self {
        let Some((now, later)) = forecast.split_first() else {
            return RainOutlook::Dry;
        };
        if now.intensity > threshold {
            Self::while_raining(now, later, threshold)
        } else {
            Self::while_dry(later, threshold)
        }
    }

    fn while_dry(later: &[Downpour], threshold: Velocity) -> Self {
        later
            .iter()
            .find(|downpour| downpour.intensity > threshold)
            .map_or(RainOutlook::Dry, |first_wet| {
                RainOutlook::StartsAt(first_wet.at)
            })
    }

    fn while_raining(now: &Downpour, later: &[Downpour], threshold: Velocity) -> Self {
        later
            .iter()
            .find(|downpour| downpour.intensity <= threshold)
            .map_or_else(
                || RainOutlook::OutlastsForecastUntil(later.last().unwrap_or(now).at),
                |first_dry| RainOutlook::StopsAt(first_dry.at),
            )
    }
}

#[derive(Deserialize)]
struct RadarNowcast {
    forecasts: Vec<RadarSlot>,
}

#[derive(Deserialize)]
struct RadarSlot {
    utcdatetime: NaiveDateTime,
    precipitation: f64,
}

impl From<RadarSlot> for Downpour {
    fn from(slot: RadarSlot) -> Self {
        Downpour {
            intensity: Velocity::new::<precipitation::millimeter_per_hour>(slot.precipitation),
            at: slot.utcdatetime.and_utc().with_timezone(&Local),
        }
    }
}

impl SnapshotSource for Rain {
    type Error = Error;
    type StreamInputs = OnBus<SystemBus, GeoCoordinates>;

    const NAME: &'static str = "Rain";

    fn delivery_stream(
        OnBus {
            bus: system_bus,
            inputs,
        }: Self::StreamInputs,
    ) -> impl Stream<Item = SnapshotDelivery<Self>> + Send {
        let http_client = HttpJsonClient::default();
        internet_connectivity_gate::while_online(system_bus, move || {
            let http_client = http_client.clone();
            PeriodicPolling::every(Duration::from_secs(60))
                .poll_deliveries(move || {
                    let http_client = http_client.clone();
                    async move { Self::poll(&http_client, inputs).await }
                })
                .map(|delivery| {
                    delivery.unavailable_when(|fetch_error| {
                        matches!(fetch_error, Error::OutsideRainRadar)
                    })
                })
        })
    }
}

impl Rain {
    async fn poll(http_client: &HttpJsonClient, here: GeoCoordinates) -> Result<Self, Error> {
        let url = format!(
            "https://graphdata.buienradar.nl/2.0/forecast/geo/Rain3Hour?lat={}&lon={}",
            here.latitude_degrees(),
            here.longitude_degrees()
        );
        let nowcast: RadarNowcast =
            http_client
                .get_json(&url, &[])
                .await
                .map_err(|error| match error {
                    http_json_client::Error::Status { status: 404, .. } => Error::OutsideRainRadar,
                    other => Error::from(other),
                })?;
        Self::try_from(
            nowcast
                .forecasts
                .into_iter()
                .map(Downpour::from)
                .collect::<Vec<_>>(),
        )
        .map_err(|EmptyForecast| Error::Malformed)
    }
}

#[derive(Debug)]
pub struct EmptyForecast;

impl TryFrom<Vec<Downpour>> for Rain {
    type Error = EmptyForecast;

    fn try_from(forecast: Vec<Downpour>) -> Result<Self, EmptyForecast> {
        let peak = forecast
            .iter()
            .max_by(|earlier, later| earlier.intensity.value.total_cmp(&later.intensity.value))
            .cloned()
            .ok_or(EmptyForecast)?;
        Ok(Rain {
            intensity: forecast.first().ok_or(EmptyForecast)?.intensity,
            peak,
            outlook: RainOutlook::from(forecast.as_slice()),
            forecast,
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, TimeZone, Utc};
    use serde_json::json;

    use super::*;

    fn september_27_utc(hour: u32, minute: u32) -> DateTime<Local> {
        Utc.with_ymd_and_hms(2026, 9, 27, hour, minute, 0)
            .unwrap()
            .with_timezone(&Local)
    }

    fn decoded_forecast(slots: &[(&str, f64)]) -> Vec<Downpour> {
        let forecasts: Vec<_> = slots
            .iter()
            .map(|(utc, millimeters)| {
                json!({
                    "datetime": "ignored",
                    "utcdatetime": utc,
                    "precipitation": millimeters,
                    "value": 0,
                })
            })
            .collect();
        let nowcast: RadarNowcast = serde_json::from_value(json!({
            "lastRefreshUtc": "2026-09-27T10:58:00",
            "forecasts": forecasts,
        }))
        .unwrap();
        nowcast.forecasts.into_iter().map(Downpour::from).collect()
    }

    #[test]
    fn dry_spell_starts_at_the_first_rain() {
        let forecast = decoded_forecast(&[
            ("2026-09-27T11:00:00", 0.0),
            ("2026-09-27T11:05:00", 0.0),
            ("2026-09-27T11:10:00", 1.2),
            ("2026-09-27T11:15:00", 0.0),
        ]);
        assert_eq!(
            RainOutlook::from(forecast.as_slice()),
            RainOutlook::StartsAt(september_27_utc(11, 10))
        );
    }

    #[test]
    fn ongoing_rain_stops_at_the_first_dry_moment() {
        let forecast = decoded_forecast(&[
            ("2026-09-27T23:50:00", 1.2),
            ("2026-09-27T23:55:00", 1.2),
            ("2026-09-28T00:00:00", 0.0),
        ]);
        assert_eq!(
            RainOutlook::from(forecast.as_slice()),
            RainOutlook::StopsAt(september_27_utc(23, 50) + TimeDelta::minutes(10))
        );
    }
}
