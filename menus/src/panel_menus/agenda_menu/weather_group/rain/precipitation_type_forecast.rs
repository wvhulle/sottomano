use chrono::{DateTime, TimeDelta, Utc};
use sottomano_surfaces::glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon};
use sottomano_system_readings::weather::{
    open_meteo_precipitation_model::{ModelQuarterHour, PrecipitationModel},
    open_meteo_temperature::SkyWetness,
};

pub const MODEL_QUARTER_HOUR: TimeDelta = TimeDelta::minutes(15);

pub fn model_quarter_text(quarter: &ModelQuarterHour) -> String {
    match quarter.condition.sky_wetness() {
        SkyWetness::Precipitating => quarter.condition.to_string(),
        SkyWetness::Dry => "Dry".to_owned(),
    }
}

pub fn model_quarter_glyph(quarter: &ModelQuarterHour, dry_glyph: IconGlyph) -> IconGlyph {
    match quarter.condition.sky_wetness() {
        SkyWetness::Precipitating => WeatherIcon::Sky(quarter.condition, quarter.daylight).into(),
        SkyWetness::Dry => dry_glyph,
    }
}

pub fn quarters_not_yet_over(
    model: &PrecipitationModel,
    now: DateTime<Utc>,
) -> impl Iterator<Item = &ModelQuarterHour> {
    model
        .quarters
        .iter()
        .filter(move |quarter| quarter.starts_at + MODEL_QUARTER_HOUR > now)
}
