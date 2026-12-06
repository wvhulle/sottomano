use iced::alignment::Horizontal;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, headed_table},
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_quantities::Quantity, localized_time::LocalizedTimeFormat},
};
use sottomano_system_readings::{
    SnapshotSource,
    weather::open_meteo_temperature::{HourlyTemperature, SkyCondition, Temperature},
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::ThermodynamicTemperature, thermodynamic_temperature::degree_celsius},
};

use super::{WeatherGroup, WeatherSource, refresh_online};
use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::agenda_menu::weather_group::{WeatherInteraction, WeatherMessage},
};

pub(crate) const TEMPERATURE_FALLBACK_GLYPH: IconGlyph =
    IconGlyph::WeatherIcon(WeatherIcon::Thermometer);

pub fn temperature_hover_card(temperature: &Temperature) -> Vec<Section> {
    let mut now_entries = Vec::new();
    if let SkyCondition::Recognized(condition) = temperature.condition {
        now_entries.push(LabeledValue::new("Sky", condition.to_string()));
    }
    now_entries.extend([
        LabeledValue::new("Temperature", weather_temperature(temperature.temp)),
        LabeledValue::new("Feels like", weather_temperature(temperature.feels)),
        LabeledValue::new("Humidity", Quantity::share(temperature.humidity)),
    ]);
    vec![
        Section::new("Now", dictionary_table(now_entries)),
        Section::new(
            "Today",
            dictionary_table([
                LabeledValue::new("Low", weather_temperature(temperature.temp_min)),
                LabeledValue::new("High", weather_temperature(temperature.temp_max)),
            ]),
        ),
        Section::new(
            "Earlier",
            headed_table(
                HOURLY_HEADINGS,
                temperature
                    .hourly
                    .earlier
                    .iter()
                    .map(hourly_temperature_table_row),
            ),
        ),
        Section::new(
            "Later",
            headed_table(
                HOURLY_HEADINGS,
                temperature
                    .hourly
                    .later
                    .iter()
                    .map(hourly_temperature_table_row),
            )
            .marked_as_continuing(),
        ),
    ]
}

const HOURLY_HEADINGS: [ColumnHeading; 3] = [
    ColumnHeading::titled("Temp"),
    ColumnHeading::untitled(),
    ColumnHeading::titled("Sky").align_x(Horizontal::Left),
];

fn hourly_temperature_table_row(hourly_temperature: &HourlyTemperature) -> TableRecord<3> {
    let (sky_icon_cell, sky_text_cell) = match hourly_temperature.condition {
        SkyCondition::Recognized(condition) => (
            ValueCell::IconGlyph(WeatherIcon::Sky(condition, hourly_temperature.daylight).into()),
            condition.to_string().into(),
        ),
        SkyCondition::UnrecognizedCode(_) => (ValueCell::Blank, ValueCell::Blank),
    };
    TableRecord::with_cells(
        ValueCell::Time {
            at: hourly_temperature.time,
            format: LocalizedTimeFormat::HourOfDay,
        },
        [
            weather_temperature(hourly_temperature.temp).into(),
            sky_icon_cell,
            sky_text_cell,
        ],
    )
}

fn celsius_text(temperature: ThermodynamicTemperature) -> String {
    format!(
        "{:.1}",
        temperature.into_format_args(degree_celsius, Abbreviation)
    )
}

fn weather_temperature(temperature: ThermodynamicTemperature) -> Quantity {
    Quantity::temperature(temperature).decimals(1)
}

pub struct OutsideTemperature<'model> {
    pub weather: &'model WeatherGroup,
}

impl<'model> PanelNode<'model> for OutsideTemperature<'model> {
    type Message = WeatherMessage;
    type Interaction = WeatherInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(Temperature::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        let Some(temperature) = self.weather.temperature.get() else {
            return NodeIcon::Glyph(TEMPERATURE_FALLBACK_GLYPH);
        };
        NodeIcon::Glyph(match temperature.condition {
            SkyCondition::Recognized(condition) => {
                WeatherIcon::Sky(condition, temperature.daylight).into()
            }
            SkyCondition::UnrecognizedCode(_) => TEMPERATURE_FALLBACK_GLYPH,
        })
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.weather
            .temperature
            .sections_described_by(temperature_hover_card)
    }
}

impl<'model> Indicator<'model> for OutsideTemperature<'model> {
    type Reading = Temperature;

    fn reading(&self) -> Held<'model, Temperature> {
        Held::from(&self.weather.temperature)
    }

    fn readout(
        &self,
        temperature: &'model Temperature,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(celsius_text(temperature.temp)),
            ..IndicatorReadout::default()
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<WeatherMessage, WeatherInteraction> {
        Refresh::Interaction(refresh_online(WeatherSource::Temperature))
    }
}
