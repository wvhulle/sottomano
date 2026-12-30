use iced::{Color, Element, Theme};

use crate::glyph_icons::{
    phosphor::{Phosphor, Weight, view_phosphor},
    simple_icons::{SimpleIcon, view_simple_icon},
    weather_icons::WeatherIcon,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconGlyph {
    Phosphor(Phosphor),
    SimpleIcon(SimpleIcon),
    WeatherIcon(WeatherIcon),
}

impl Default for IconGlyph {
    fn default() -> Self {
        Phosphor::Question(Weight::Regular).into()
    }
}

impl IconGlyph {
    #[must_use]
    pub const fn with_weight(self, weight: Weight) -> Self {
        match self {
            IconGlyph::Phosphor(icon) => IconGlyph::Phosphor(icon.with_weight(weight)),
            IconGlyph::SimpleIcon(_) | IconGlyph::WeatherIcon(_) => self,
        }
    }

    #[must_use]
    pub const fn svg_data(self) -> &'static [u8] {
        match self {
            IconGlyph::Phosphor(icon) => icon.svg_data(),
            IconGlyph::SimpleIcon(icon) => icon.svg_data(),
            IconGlyph::WeatherIcon(icon) => icon.weather_svg().svg_data(),
        }
    }

    #[must_use]
    pub fn slug(self) -> String {
        match self {
            IconGlyph::Phosphor(icon) => format!("phosphor-{}", icon.slug()),
            IconGlyph::SimpleIcon(icon) => format!("simple-{}", icon.slug()),
            IconGlyph::WeatherIcon(icon) => format!("weather-{}", icon.weather_svg().slug()),
        }
    }

    #[must_use]
    pub fn view<'view, Message: 'view>(
        self,
        size: f32,
        color: impl Fn(&Theme) -> Color + 'view,
    ) -> Element<'view, Message> {
        match self {
            IconGlyph::Phosphor(icon) => view_phosphor(icon, size, color),
            IconGlyph::SimpleIcon(icon) => view_simple_icon(icon, size, color),
            IconGlyph::WeatherIcon(icon) => icon.view(size, color),
        }
    }
}
