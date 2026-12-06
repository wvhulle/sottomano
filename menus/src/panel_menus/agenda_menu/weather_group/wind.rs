use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::weather_icons::WeatherIcon,
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    localized_text::localized_quantities::Quantity,
};
use sottomano_system_readings::{SnapshotSource, weather::open_meteo_wind::Wind};
use sottomano_toml_config::{Config, severity::Severity};

use super::{WeatherGroup, WeatherSource, refresh_online};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Refresh},
    },
    panel_menus::agenda_menu::weather_group::{WeatherInteraction, WeatherMessage},
};

pub fn wind_hover_card(wind: &Wind) -> Vec<Section> {
    vec![Section::new(
        "Now",
        dictionary_table([
            LabeledValue::new("Speed", Quantity::wind_speed(wind.speed)),
            LabeledValue::new("Beaufort", Quantity::count(wind.beaufort())),
            LabeledValue::new("Gusts", Quantity::wind_speed(wind.gusts)),
            LabeledValue::new("From", wind.compass_point()),
            LabeledValue::new("Bearing", Quantity::angle(wind.direction)),
        ]),
    )]
}

pub struct WindForce<'model> {
    pub weather: &'model WeatherGroup,
}

impl<'model> PanelNode<'model> for WindForce<'model> {
    type Message = WeatherMessage;
    type Interaction = WeatherInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(Wind::NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(WeatherIcon::StrongWind.into())
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.weather.wind.sections_described_by(wind_hover_card)
    }
}

impl<'model> Indicator<'model> for WindForce<'model> {
    type Reading = Wind;

    fn reading(&self) -> Held<'model, Wind> {
        Held::from(&self.weather.wind)
    }

    fn readout(
        &self,
        wind: &'model Wind,
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: ReadoutLabel::Labeled(format!(
                "{} Bft {}",
                wind.beaufort(),
                wind.compass_point()
            )),
            ..IndicatorReadout::default()
        }
    }

    fn alert(&self, wind: &'model Wind, _config: &'model Config, _clock: Clock) -> IndicatorAlert {
        IndicatorAlert::of_severity(
            Wind::NAME,
            match wind.beaufort() {
                0..=6 => Severity::Normal,
                7..=8 => Severity::Warning,
                _ => Severity::Critical,
            },
        )
    }

    fn refresh(&self, _config: &Config) -> Refresh<WeatherMessage, WeatherInteraction> {
        Refresh::Interaction(refresh_online(WeatherSource::Wind))
    }
}
