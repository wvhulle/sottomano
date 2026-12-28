use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    weather::{
        open_meteo_pollen::{Allergen, PollenForecastSource},
        open_meteo_temperature::OutdoorTemperatureSource,
        open_meteo_wind::WindSource,
        situo_location_fix::LocationUpdateSource,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WeatherIndicatorKey {
    WeatherLocation,
    OutsideTemperature,
    RainOutlook,
    WindForce,
    Allergen(Allergen),
    PollenSource,
}

impl Display for WeatherIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            WeatherIndicatorKey::WeatherLocation => formatter.write_str(LocationUpdateSource::NAME),
            WeatherIndicatorKey::OutsideTemperature => {
                formatter.write_str(OutdoorTemperatureSource::NAME)
            }
            WeatherIndicatorKey::RainOutlook => formatter.write_str("Rain"),
            WeatherIndicatorKey::WindForce => formatter.write_str(WindSource::NAME),
            WeatherIndicatorKey::Allergen(allergen) => formatter.write_str(allergen.name()),
            WeatherIndicatorKey::PollenSource => formatter.write_str(PollenForecastSource::NAME),
        }
    }
}
