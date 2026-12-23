use std::sync::Arc;

use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, alignment::Horizontal};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage, NodeValue,
    PanelItem, PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    hover_cards::{
        hover_card_body::{
            Caption, SectionBody, SectionContent, dictionary_table, headed_grouped_table,
            shown_hover_card::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        latest_source_value::LatestSourceValue,
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_quantities::Quantity, localized_time::LocalizedTimeFormat},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_figures},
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
    pub temperature: LatestSourceValue<OutdoorTemperatureSource>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum OutsideTemperatureMessage {
    Temperature(Result<Arc<Temperature>, <OutdoorTemperatureSource as Source>::SourceError>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for OutsideTemperatureMessage {
    fn from(message: NodeStateMessage) -> Self {
        OutsideTemperatureMessage::State(message)
    }
}

impl OutsideTemperature {
    pub fn icon_view<'node, Message: 'node>(&self, config: &Config) -> Element<'node, Message> {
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

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
    ) -> Element<'node, OutsideTemperatureMessage> {
        NodeValue::from(&self.temperature).view(config, |temperature| {
            panel_figures(&config.theme.font, celsius_text(temperature.temp)).into()
        })
    }
}

impl PanelNode for OutsideTemperature {
    type Message = OutsideTemperatureMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, OutsideTemperatureMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(self.value_view(config))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config))
                .value(self.value_view(config))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config),
        }
    }

    fn update(
        &mut self,
        message: OutsideTemperatureMessage,
        _config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<OutsideTemperatureMessage> {
        match message {
            OutsideTemperatureMessage::Temperature(delivery) => {
                self.temperature.receive_polled(delivery, clock);
                NodeAction::None
            }
            OutsideTemperatureMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for OutsideTemperature {
    fn name(&self) -> NodeName {
        NodeName::fixed(OutdoorTemperatureSource::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        self.gestures(config, from_parent).hover_card([
            self.temperature.section(temperature_section),
            self.temperature
                .titled_section("Hourly temperature", |temperature_value| {
                    hourly_temperature_section(&HourlyForecast::from(temperature_value))
                }),
        ])
    }
}
