use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::Section,
    indicator_group_identity::NodeName, shell_theme::status_look::StatusLook,
};
use sottomano_toml_config::Config;

use super::{
    RAIN_FALLBACK_GLYPH, RainForecast, RainSources, precipitation_model_hover_card, rain_hover_card,
};
use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Absence, Held, Indicator, PanelNode, Presence, Refresh},
    },
    panel_menus::agenda_menu::weather_group::{
        WeatherGroup, WeatherInteraction, WeatherMessage, WeatherSource, rain::RAIN_INDICATOR_NAME,
        refresh_online,
    },
};

impl WeatherGroup {
    pub(in crate::panel_menus::agenda_menu::weather_group) fn rain_forecast<'forecast>(
        &'forecast self,
        config: &'forecast Config,
    ) -> Option<RainForecast<'forecast>> {
        let visible_radar = self.rain.get();
        let visible_model = self.precipitation_model.get();
        let sources = match visible_radar {
            Some(radar) => match visible_model {
                Some(model) => RainSources::RadarAndModel { radar, model },
                None => RainSources::Radar(radar),
            },
            None => RainSources::Model(visible_model?),
        };
        Some(RainForecast {
            sources,
            alerts: &config.panel_menus.agenda.weather.rain_alerts,
        })
    }

    pub(in crate::panel_menus::agenda_menu::weather_group) fn rain_hover_card(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Vec<Section> {
        let Some(forecast) = self.rain_forecast(config) else {
            let radar_sections = self
                .rain
                .sections_described_by(|snapshot| rain_hover_card(snapshot, clock));
            if radar_sections.is_empty() {
                return self.precipitation_model.sections_described_by(|snapshot| {
                    precipitation_model_hover_card(snapshot, clock)
                });
            }
            return radar_sections;
        };
        let forecast_sections = forecast.hover_card(clock);
        let mut sections = match forecast.sources {
            RainSources::Model(_) => self.precipitation_model.hover_card_with(forecast_sections),
            RainSources::RadarAndModel { .. } | RainSources::Radar(_) => {
                self.rain.hover_card_with(forecast_sections)
            }
        };
        if self.rain.failure().is_some() {
            sections.extend(self.rain.hover_card_with(Vec::new()));
        }
        sections
    }
}

pub struct RainOutlook<'model> {
    pub weather: &'model WeatherGroup,
}

impl<'model> PanelNode<'model> for RainOutlook<'model> {
    type Message = WeatherMessage;
    type Interaction = WeatherInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(RAIN_INDICATOR_NAME)
    }

    fn icon(&self, config: &Config) -> NodeIcon {
        NodeIcon::Glyph(match self.weather.rain_forecast(config) {
            Some(forecast) => forecast.glyph(),
            None => RAIN_FALLBACK_GLYPH,
        })
    }

    fn children(&self, config: &'model Config, clock: Clock) -> Vec<Section> {
        self.weather.rain_hover_card(config, clock)
    }
}

impl<'model> Indicator<'model> for RainOutlook<'model> {
    type Reading = WeatherGroup;

    fn reading(&self) -> Held<'model, WeatherGroup> {
        match (
            self.weather.rain.get(),
            self.weather.precipitation_model.get(),
            self.weather.rain.failure(),
            self.weather.precipitation_model.failure(),
        ) {
            (Some(_), _, _, _) | (_, Some(_), _, _) => Held::Current(self.weather),
            (None, None, Some(failure), _) => Held::Absent(Absence {
                status_look: failure.shown_status_look(),
                presence: Presence::Listed,
            }),
            (None, None, None, Some(failure)) => Held::Absent(Absence {
                status_look: failure.shown_status_look(),
                presence: Presence::Listed,
            }),
            (None, None, None, None) => Held::Absent(Absence {
                status_look: StatusLook::default(),
                presence: Presence::Unlisted,
            }),
        }
    }

    fn readout(
        &self,
        weather: &'model WeatherGroup,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorReadout {
        let Some(forecast) = weather.rain_forecast(config) else {
            return IndicatorReadout::default();
        };
        IndicatorReadout {
            label: match forecast.label_text(clock, config.calendar.locale) {
                Some(label) if !label.is_empty() => ReadoutLabel::Labeled(label),
                Some(_) | None => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        weather: &'model WeatherGroup,
        config: &'model Config,
        clock: Clock,
    ) -> IndicatorAlert {
        match weather.rain_forecast(config) {
            Some(forecast) => forecast.alert(clock, config.calendar.locale),
            None => IndicatorAlert::new(RAIN_INDICATOR_NAME, StatusLook::default()),
        }
    }

    fn refresh(&self, _config: &Config) -> Refresh<WeatherMessage, WeatherInteraction> {
        Refresh::Interaction(refresh_online(WeatherSource::Rain))
    }
}
