use corredo::theming::tinted_svg_icon;
use iced::{Color, Element, Theme};
use sottomano_system_readings::weather::open_meteo_temperature::{
    Daylight::{self, Day, Night},
    Intensity,
    WeatherCondition::{
        self, Clear, Drizzle, Fog, FreezingDrizzle, FreezingRain, MainlyClear, Overcast,
        PartlyCloudy, Rain, RainShowers, RimeFog, Snow, SnowGrains, SnowShowers, Thunderstorm,
        ThunderstormWithHail,
    },
};
use sottomano_weather_icons::WeatherSvg;

use crate::glyph_icons::icon_glyph::IconGlyph;

const INK_FRACTION: f32 = 22.0 / 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeatherIcon {
    Sky(WeatherCondition, Daylight),
    Sprinkle,
    Rain,
    Raindrops,
    Raindrop,
    Thermometer,
    Sunrise,
    Sunset,
    StrongWind,
}

impl WeatherIcon {
    #[must_use]
    pub const fn weather_svg(self) -> WeatherSvg {
        match self {
            WeatherIcon::Sky(condition, daylight) => sky_weather_svg(condition, daylight),
            WeatherIcon::Sprinkle => WeatherSvg::Sprinkle,
            WeatherIcon::Rain => WeatherSvg::Rain,
            WeatherIcon::Raindrops => WeatherSvg::Raindrops,
            WeatherIcon::Raindrop => WeatherSvg::Raindrop,
            WeatherIcon::Thermometer => WeatherSvg::Thermometer,
            WeatherIcon::Sunrise => WeatherSvg::Sunrise,
            WeatherIcon::Sunset => WeatherSvg::Sunset,
            WeatherIcon::StrongWind => WeatherSvg::StrongWind,
        }
    }

    #[must_use]
    pub fn view<'view, Message: 'view>(
        self,
        ink_size: f32,
        color: impl Fn(&Theme) -> Color + 'view,
    ) -> Element<'view, Message> {
        tinted_svg_icon(
            self.weather_svg().svg_data(),
            ink_size / INK_FRACTION,
            color,
        )
    }
}

const fn sky_weather_svg(condition: WeatherCondition, daylight: Daylight) -> WeatherSvg {
    match (condition, daylight) {
        (Clear, Day) => WeatherSvg::DaySunny,
        (Clear, Night) => WeatherSvg::NightClear,
        (MainlyClear, Day) => WeatherSvg::DaySunnyOvercast,
        (MainlyClear, Night) => WeatherSvg::NightAltPartlyCloudy,
        (PartlyCloudy, Day) => WeatherSvg::DayCloudy,
        (PartlyCloudy, Night) => WeatherSvg::NightAltCloudy,
        (Overcast, Day) => WeatherSvg::DayCloudyHigh,
        (Overcast, Night) => WeatherSvg::NightAltCloudyHigh,
        (Fog | RimeFog, Day) => WeatherSvg::DayFog,
        (Fog | RimeFog, Night) => WeatherSvg::NightFog,
        (Drizzle(_), Day) => WeatherSvg::DaySprinkle,
        (Drizzle(_), Night) => WeatherSvg::NightAltSprinkle,
        (FreezingDrizzle(_), Day) => WeatherSvg::DayRainMix,
        (FreezingDrizzle(_), Night) => WeatherSvg::NightAltRainMix,
        (Rain(_), Day) => WeatherSvg::DayRain,
        (Rain(_), Night) => WeatherSvg::NightAltRain,
        (FreezingRain(_), Day) => WeatherSvg::DaySleet,
        (FreezingRain(_), Night) => WeatherSvg::NightAltSleet,
        (Snow(_) | SnowShowers(_) | SnowGrains, Day) => WeatherSvg::DaySnow,
        (Snow(_) | SnowShowers(_) | SnowGrains, Night) => WeatherSvg::NightAltSnow,
        (RainShowers(_), Day) => WeatherSvg::DayShowers,
        (RainShowers(_), Night) => WeatherSvg::NightAltShowers,
        (Thunderstorm, Day) => WeatherSvg::DayThunderstorm,
        (Thunderstorm, Night) => WeatherSvg::NightAltThunderstorm,
        (ThunderstormWithHail(Intensity::Heavy), Day) => WeatherSvg::DayHail,
        (ThunderstormWithHail(Intensity::Heavy), Night) => WeatherSvg::NightAltHail,
        (ThunderstormWithHail(_), Day) => WeatherSvg::DayStormShowers,
        (ThunderstormWithHail(_), Night) => WeatherSvg::NightAltStormShowers,
    }
}

impl From<WeatherIcon> for IconGlyph {
    fn from(icon: WeatherIcon) -> Self {
        IconGlyph::WeatherIcon(icon)
    }
}
