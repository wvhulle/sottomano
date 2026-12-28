use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{popovers::ControlledValue, theming::text_color};
use iced::{Element, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, NodeAction, NodeValue, Presence, SectionNode,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, headed_grouped_table,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    localized_text::{localized_quantities::Quantity, localized_time::LocalizedTimeFormat},
    shell_theme::themed_text::panel_figures,
};
use sottomano_system_readings::{
    Source,
    weather::open_meteo_temperature::{
        HourlyForecast, HourlyTemperature, OutdoorTemperatureSource, SkyCondition, Temperature,
    },
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::ThermodynamicTemperature, thermodynamic_temperature::degree_celsius},
};

use crate::agenda_menu::weather_group::{
    WeatherGroup, WeatherIndicatorMessage, WeatherInput, presence_once_located,
};

pub const TEMPERATURE_FALLBACK_GLYPH: IconGlyph = IconGlyph::WeatherIcon(WeatherIcon::Thermometer);

#[must_use]
pub fn temperature_section(temperature: &Temperature) -> SectionBody {
    let sky_entry = match temperature.condition {
        SkyCondition::Recognized(condition) => {
            Some(LabeledValue::new("Sky", condition.to_string()))
        }
        SkyCondition::UnrecognizedCode(_) => None,
    };
    SectionBody::from(dictionary_table(sky_entry.into_iter().chain([
        LabeledValue::new("Temperature", weather_temperature(temperature.temp)),
        LabeledValue::new("Feels like", weather_temperature(temperature.feels)),
        LabeledValue::new("Humidity", Quantity::share(temperature.humidity)),
        LabeledValue::new("Low today", weather_temperature(temperature.temp_min)),
        LabeledValue::new("High today", weather_temperature(temperature.temp_max)),
    ])))
}

fn hourly_temperature_section(hourly: &HourlyForecast) -> SectionBody {
    SectionBody {
        caption: Caption::Captioned("Earlier hours, then the hours ahead.".into()),
        content: SectionContent::Table(
            headed_grouped_table(
                HOURLY_HEADINGS,
                [&hourly.earlier, &hourly.later]
                    .map(|hours| hours.iter().map(hourly_temperature_table_row)),
            )
            .marked_as_continuing(),
        ),
    }
}

const HOURLY_TEMPERATURE_TITLE: &str = "Hourly temperature";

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

pub struct OutsideTemperature {
    pub state: ChildState,
    pub temperature: LatestSourceValue<OutdoorTemperatureSource>,
    pub sections: BTreeMap<OutsideTemperatureSection, SectionNode<OutsideTemperature>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutsideTemperatureSection {
    Current,
    Hourly,
}

impl Default for OutsideTemperature {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            temperature: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    OutsideTemperatureSection::Current,
                    SectionNode::<OutsideTemperature>::listed(
                        OutdoorTemperatureSource::NAME,
                        |node, _input, _config, _clock| {
                            node.temperature.section(temperature_section)
                        },
                    ),
                ),
                (
                    OutsideTemperatureSection::Hourly,
                    SectionNode::<OutsideTemperature>::listed(
                        HOURLY_TEMPERATURE_TITLE,
                        |node, _input, _config, _clock| {
                            node.temperature.titled_section(
                                HOURLY_TEMPERATURE_TITLE,
                                |temperature| {
                                    hourly_temperature_section(&HourlyForecast::from(temperature))
                                },
                            )
                        },
                    ),
                ),
            ]),
        }
    }
}

impl Display for OutsideTemperature {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(OutdoorTemperatureSource::NAME)
    }
}

impl Index<OutsideTemperatureSection> for OutsideTemperature {
    type Output = SectionNode<OutsideTemperature>;

    fn index(&self, section: OutsideTemperatureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for OutsideTemperature {
    type ChildKey = OutsideTemperatureSection;
    type Child = SectionNode<OutsideTemperature>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = OutsideTemperatureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WeatherGroup> for OutsideTemperature {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WeatherInput<'_>, _clock: Clock) -> Presence {
        presence_once_located(input, Presence::Listed)
    }

    fn icon<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, WeatherIndicatorMessage> {
        let glyph = match self.temperature.get() {
            Some(temperature) => match temperature.condition {
                SkyCondition::Recognized(condition) => {
                    WeatherIcon::Sky(condition, temperature.daylight).into()
                }
                SkyCondition::UnrecognizedCode(_) => TEMPERATURE_FALLBACK_GLYPH,
            },
            None => TEMPERATURE_FALLBACK_GLYPH,
        };
        glyph.view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, WeatherIndicatorMessage> {
        ControlledValue::Uncontrolled(
            NodeValue::from(&self.temperature).view(config, |temperature| {
                panel_figures(&config.theme.font, celsius_text(temperature.temp)).into()
            }),
        )
    }

    fn update(
        &mut self,
        message: WeatherIndicatorMessage,
        _input: WeatherInput<'_>,
        _config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<WeatherIndicatorMessage>> {
        if let WeatherIndicatorMessage::Temperature(delivery) = message {
            self.temperature.receive(delivery, clock);
        }
        NodeAction::None
    }
}
