use std::{
    cmp::Reverse,
    fmt::{Display, Formatter, Result as FmtResult},
};

use chrono::{DateTime, Local, TimeDelta, Utc};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::weather::{
    buienradar_rain::{Downpour, Rain},
    open_meteo_precipitation_model::{ModelQuarterHour, PrecipitationModel},
    open_meteo_temperature::SkyWetness,
};
use uom::si::f64::Velocity;

use crate::panel_menus::agenda_menu::weather_group::rain_indicator::precipitation_type_forecast::{
    MODEL_QUARTER_HOUR, quarters_not_yet_over,
};

pub const RADAR_FRAME_LENGTH: TimeDelta = TimeDelta::minutes(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RainForecastMethod {
    NumericalWeatherModel,
    RadarNowcast,
}

impl Display for RainForecastMethod {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            RainForecastMethod::NumericalWeatherModel => "model",
            RainForecastMethod::RadarNowcast => "radar",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RainRateIndicator<'forecast> {
    RadarFrame(&'forecast Downpour),
    ModelQuarter(&'forecast ModelQuarterHour),
}

impl RainRateIndicator<'_> {
    pub fn starts_at(self) -> DateTime<Utc> {
        match self {
            RainRateIndicator::RadarFrame(frame) => frame.at.to_utc(),
            RainRateIndicator::ModelQuarter(quarter) => quarter.starts_at,
        }
    }

    fn ends_at(self) -> DateTime<Utc> {
        match self {
            RainRateIndicator::RadarFrame(frame) => frame.at.to_utc() + RADAR_FRAME_LENGTH,
            RainRateIndicator::ModelQuarter(quarter) => quarter.starts_at + MODEL_QUARTER_HOUR,
        }
    }

    pub fn intensity(self) -> Velocity {
        match self {
            RainRateIndicator::RadarFrame(frame) => frame.intensity,
            RainRateIndicator::ModelQuarter(quarter) => quarter.intensity,
        }
    }

    pub fn sky_wetness(self) -> SkyWetness {
        match self {
            RainRateIndicator::RadarFrame(frame) if frame.intensity > Velocity::default() => {
                SkyWetness::Precipitating
            }
            RainRateIndicator::RadarFrame(_) => SkyWetness::Dry,
            RainRateIndicator::ModelQuarter(quarter) => quarter.condition.sky_wetness(),
        }
    }
}

pub struct RankedRateSource<'forecast> {
    pub method: RainForecastMethod,
    pub provider_name: &'static str,
    pub samples: Vec<RainRateIndicator<'forecast>>,
}

pub trait RankedRainProvider {
    const METHOD: RainForecastMethod;
    const PROVIDER_NAME: &'static str;

    fn upcoming_rate_indicators(&self, clock: Clock) -> Vec<RainRateIndicator<'_>>;

    fn ranked_rate_source(&self, clock: Clock) -> RankedRateSource<'_> {
        RankedRateSource {
            method: Self::METHOD,
            provider_name: Self::PROVIDER_NAME,
            samples: self.upcoming_rate_indicators(clock),
        }
    }
}

pub fn frames_not_yet_over(forecast: &[Downpour], now: DateTime<Local>) -> &[Downpour] {
    let elapsed = forecast
        .iter()
        .take_while(|frame| frame.at + RADAR_FRAME_LENGTH <= now)
        .count();
    &forecast[elapsed..]
}

impl RankedRainProvider for Rain {
    const METHOD: RainForecastMethod = RainForecastMethod::RadarNowcast;
    const PROVIDER_NAME: &'static str = "Buienradar";

    fn upcoming_rate_indicators(&self, clock: Clock) -> Vec<RainRateIndicator<'_>> {
        frames_not_yet_over(&self.forecast, clock.local())
            .iter()
            .map(RainRateIndicator::RadarFrame)
            .collect()
    }
}

impl RankedRainProvider for PrecipitationModel {
    const METHOD: RainForecastMethod = RainForecastMethod::NumericalWeatherModel;
    const PROVIDER_NAME: &'static str = "Open-Meteo";

    fn upcoming_rate_indicators(&self, clock: Clock) -> Vec<RainRateIndicator<'_>> {
        quarters_not_yet_over(self, clock.utc())
            .map(RainRateIndicator::ModelQuarter)
            .collect()
    }
}

pub fn ranked_by_method(mut rate_sources: Vec<RankedRateSource<'_>>) -> Vec<RankedRateSource<'_>> {
    rate_sources.sort_by_key(|source| Reverse(source.method));
    rate_sources
}

pub fn rate_indicators_by_rank(
    rate_sources: Vec<RankedRateSource<'_>>,
) -> Vec<RainRateIndicator<'_>> {
    ranked_by_method(rate_sources)
        .into_iter()
        .fold(Vec::new(), |mut timeline, source| {
            let covered_until = timeline.last().copied().map(RainRateIndicator::ends_at);
            timeline.extend(source.samples.into_iter().filter(|sample| {
                covered_until.is_none_or(|covered_until| sample.starts_at() >= covered_until)
            }));
            timeline
        })
}
