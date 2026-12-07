use corredo::{
    popovers::{MenuRow, MenuRowContent},
    theming::text_color,
};
use iced::{Element, alignment::Horizontal};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    hover_cards::{
        hover_card_body::{
            Section, dictionary_table, headed_table, hover_card_source_delivery::HoverCard,
        },
        keyed_record_table::{ColumnHeading, TableRecord},
        value_cells::{LabeledValue, ValueCell},
    },
    indicator_group_identity::NodeName,
    localized_text::{localized_quantities::Quantity, localized_time::LocalizedTimeFormat},
    shell_theme::{menu_row_metrics::menu_metrics, themed_text::panel_text},
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
    weather::open_meteo_temperature::{HourlyTemperature, SkyCondition, Temperature},
};
use sottomano_toml_config::Config;
use uom::{
    fmt::DisplayStyle::Abbreviation,
    si::{f64::ThermodynamicTemperature, thermodynamic_temperature::degree_celsius},
};

use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        NodeValue, PanelItem, PanelNode,
    },
    subscribed_snapshot::SubscribedSnapshot,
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
    let mut sections = vec![
        Section::new("Now", dictionary_table(now_entries)),
        Section::new(
            "Today",
            dictionary_table([
                LabeledValue::new("Low", weather_temperature(temperature.temp_min)),
                LabeledValue::new("High", weather_temperature(temperature.temp_max)),
            ]),
        ),
    ];
    if !temperature.hourly.earlier.is_empty() {
        sections.push(Section::new(
            "Earlier",
            headed_table(
                HOURLY_HEADINGS,
                temperature
                    .hourly
                    .earlier
                    .iter()
                    .map(hourly_temperature_table_row),
            ),
        ));
    }
    if !temperature.hourly.later.is_empty() {
        sections.push(Section::new(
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
        ));
    }
    sections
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
    pub temperature: SubscribedSnapshot<Temperature>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum OutsideTemperatureMessage {
    Temperature(SnapshotFetch<Temperature>),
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
            panel_text(&config.theme.font, celsius_text(temperature.temp)).into()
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
                self.temperature.receive(delivery, clock);
                NodeAction::None
            }
            OutsideTemperatureMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for OutsideTemperature {
    fn name(&self) -> NodeName {
        NodeName::fixed(Temperature::NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            self.temperature
                .sections_described_by(temperature_hover_card)
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
