use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildEvent, ChildState, IndicatorNode, MissingCause, NodeAction, NodeValue, Presence,
    SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, weather_icons::WeatherIcon},
    hover_cards::{hover_card_body::Section, latest_source_value::LatestSourceValue},
    shell_theme::{engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_text},
};
use sottomano_system_readings::{
    Source,
    weather::{
        buienradar_rain::RainSource, open_meteo_precipitation_model::PrecipitationModelSource,
    },
};
use sottomano_toml_config::{Config, panel_menus::agenda_menu::rain_alerts::DEFAULT_RAIN_ALERTS};

use super::{
    RAIN_INDICATOR_NAME, RainForecast, RainSources, precipitation_model_section, rain_section,
};
use crate::agenda_menu::weather_group::{
    WeatherGroup, WeatherIndicatorMessage, WeatherInput, presence_once_located,
};

const TIMELINE_TITLE: &str = "Timeline";

pub struct RainOutlook {
    pub state: ChildState,
    pub rain: LatestSourceValue<RainSource>,
    pub precipitation_model: LatestSourceValue<PrecipitationModelSource>,
    pub sections: BTreeMap<RainOutlookSection, SectionNode<RainOutlook>>,
}

impl RainOutlook {
    fn sources(&self) -> Option<RainSources<'_>> {
        let modelled = self.precipitation_model.get();
        match self.rain.get() {
            Some(radar) => Some(match modelled {
                Some(model) => RainSources::RadarAndModel { radar, model },
                None => RainSources::Radar(radar),
            }),
            None => modelled.map(RainSources::Model),
        }
    }

    fn rain_forecast<'forecast>(
        &'forecast self,
        config: &'forecast Config,
    ) -> Option<RainForecast<'forecast>> {
        Some(RainForecast {
            sources: self.sources()?,
            alerts: &config.panel_menus.agenda.weather.rain_alerts,
        })
    }

    fn outlook_value(&self) -> NodeValue<'_, Self> {
        if self.rain.get().is_some() || self.precipitation_model.get().is_some() {
            return NodeValue::Fresh(self);
        }
        let missing_cause = self
            .rain
            .failure()
            .or_else(|| self.precipitation_model.failure())
            .map(|_read_failure| MissingCause::Failed);
        match missing_cause {
            Some(cause) => NodeValue::Missing(cause),
            None => NodeValue::Missing(MissingCause::Absent),
        }
    }

    fn radar_presence(&self) -> Presence {
        match self.sources() {
            Some(RainSources::Model(_)) if self.rain.failure().is_none() => Presence::Unlisted,
            Some(_) | None => Presence::Listed,
        }
    }

    fn model_presence(&self) -> Presence {
        match self.sources() {
            Some(RainSources::RadarAndModel { .. } | RainSources::Radar(_)) => Presence::Unlisted,
            Some(RainSources::Model(_)) | None => Presence::Listed,
        }
    }

    fn timeline_presence(&self, clock: Clock) -> Presence {
        let timeline = self.sources().and_then(|sources| {
            RainForecast {
                sources,
                alerts: &DEFAULT_RAIN_ALERTS,
            }
            .timeline_body(clock)
        });
        match timeline {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }

    fn radar_section(&self, config: &Config, clock: Clock) -> Section {
        self.rain.section(|rain| match self.rain_forecast(config) {
            Some(forecast) => forecast.summary_section(clock),
            None => rain_section(rain, clock),
        })
    }

    fn model_section(&self, config: &Config, clock: Clock) -> Section {
        self.precipitation_model
            .section(|model| match self.rain_forecast(config) {
                Some(forecast) => forecast.summary_section(clock),
                None => precipitation_model_section(model, clock),
            })
    }

    fn timeline_section(&self, config: &Config, clock: Clock) -> Section {
        let timeline_body = || {
            self.rain_forecast(config)
                .and_then(|forecast| forecast.timeline_body(clock))
                .expect("the timeline is listed only while rain is ahead")
        };
        match self.sources() {
            Some(RainSources::RadarAndModel { .. } | RainSources::Radar(_)) => self
                .rain
                .titled_section(TIMELINE_TITLE, |_| timeline_body()),
            Some(RainSources::Model(_)) | None => self
                .precipitation_model
                .titled_section(TIMELINE_TITLE, |_| timeline_body()),
        }
    }

    fn raised_alert(
        &mut self,
        input: WeatherInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<WeatherIndicatorMessage>> {
        match self.rain_forecast(config) {
            Some(forecast) => {
                let alert = forecast.alert(clock, config.calendar.locale);
                let title = self.to_string();
                self.state
                    .raised(alert, title, config, clock, input.group_state)
            }
            None => NodeAction::None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RainOutlookSection {
    Model,
    Radar,
    Timeline,
}

impl Default for RainOutlook {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            rain: LatestSourceValue::default(),
            precipitation_model: LatestSourceValue::default(),
            sections: BTreeMap::from([
                (
                    RainOutlookSection::Model,
                    SectionNode::<RainOutlook> {
                        title: PrecipitationModelSource::NAME,
                        presence: |node, _input| node.model_presence(),
                        draw: |node, _input, config, clock| node.model_section(config, clock),
                    },
                ),
                (
                    RainOutlookSection::Radar,
                    SectionNode::<RainOutlook> {
                        title: RainSource::NAME,
                        presence: |node, _input| node.radar_presence(),
                        draw: |node, _input, config, clock| node.radar_section(config, clock),
                    },
                ),
                (
                    RainOutlookSection::Timeline,
                    SectionNode::<RainOutlook> {
                        title: TIMELINE_TITLE,
                        presence: |node, input| node.timeline_presence(input.clock),
                        draw: |node, _input, config, clock| node.timeline_section(config, clock),
                    },
                ),
            ]),
        }
    }
}

impl Display for RainOutlook {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(RAIN_INDICATOR_NAME)
    }
}

impl Index<RainOutlookSection> for RainOutlook {
    type Output = SectionNode<RainOutlook>;

    fn index(&self, section: RainOutlookSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for RainOutlook {
    type ChildKey = RainOutlookSection;
    type Child = SectionNode<RainOutlook>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = RainOutlookSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<WeatherGroup> for RainOutlook {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: WeatherInput<'_>, _clock: Clock) -> Presence {
        presence_once_located(input, self.outlook_value().presence(|_| Presence::Listed))
    }

    fn node_glyph(&self) -> IconGlyph {
        WeatherIcon::Raindrop.into()
    }

    fn icon<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, WeatherIndicatorMessage> {
        match self.rain_forecast(config) {
            Some(forecast) => status_glyph(
                forecast.glyph(),
                self.state
                    .indicator()
                    .recovery
                    .shown_look(forecast.status_look(clock), clock),
                config.theme.font.icon_size_px,
            ),
            None => status_glyph(
                self.node_glyph(),
                StatusLook::default(),
                config.theme.font.icon_size_px,
            ),
        }
    }

    fn value<'node>(
        &'node self,
        _input: WeatherInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, WeatherIndicatorMessage> {
        ControlledValue::Uncontrolled(self.outlook_value().view(config, |outlook| {
            let label = outlook
                .rain_forecast(config)
                .and_then(|forecast| forecast.label_text(clock, config.calendar.locale));
            match label {
                Some(label) if !label.is_empty() => panel_text(&config.theme.font, label).into(),
                Some(_) | None => Space::new().into(),
            }
        }))
    }

    fn update(
        &mut self,
        message: WeatherIndicatorMessage,
        input: WeatherInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<WeatherIndicatorMessage>> {
        match message {
            WeatherIndicatorMessage::Rain(delivery) => self.rain.receive(delivery, clock),
            WeatherIndicatorMessage::PrecipitationModel(delivery) => {
                self.precipitation_model.receive(delivery, clock);
            }
            WeatherIndicatorMessage::Temperature(_) | WeatherIndicatorMessage::Wind(_) => {
                return NodeAction::None;
            }
        }
        self.raised_alert(input, config, clock)
    }
}
