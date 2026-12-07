use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::{
    SnapshotFetch,
    weather::{buienradar_rain::Rain, open_meteo_precipitation_model::PrecipitationModel},
};
use sottomano_toml_config::Config;

use super::{
    RAIN_FALLBACK_GLYPH, RAIN_INDICATOR_NAME, RainForecast, RainSources,
    precipitation_model_hover_card, rain_hover_card,
};
use crate::group_indicators::{
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, MissingCause, NodeAction,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub struct RainOutlook {
    pub rain: SubscribedSnapshot<Rain>,
    pub precipitation_model: SubscribedSnapshot<PrecipitationModel>,
    pub state: IndicatorState,
}

#[derive(Debug, Clone)]
pub enum RainOutlookMessage {
    Rain(SnapshotFetch<Rain>),
    PrecipitationModel(SnapshotFetch<PrecipitationModel>),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for RainOutlookMessage {
    fn from(message: NodeStateMessage) -> Self {
        RainOutlookMessage::State(message)
    }
}

impl RainOutlook {
    fn rain_forecast<'forecast>(
        &'forecast self,
        config: &'forecast Config,
    ) -> Option<RainForecast<'forecast>> {
        let visible_model = self.precipitation_model.get();
        let sources = match self.rain.get() {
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

    fn value(&self) -> NodeValue<'_, Self> {
        if self.rain.get().is_some() || self.precipitation_model.get().is_some() {
            return NodeValue::Fresh(self);
        }
        let missing_cause = self
            .rain
            .failure()
            .map(MissingCause::from)
            .or_else(|| self.precipitation_model.failure().map(MissingCause::from));
        match missing_cause {
            Some(cause) => NodeValue::Missing(cause),
            None => NodeValue::Missing(MissingCause::Absent),
        }
    }

    #[must_use]
    pub fn presence(&self) -> Presence {
        match self.value() {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Listed,
        }
    }

    fn icon_view<'node>(
        &self,
        config: &Config,
        clock: Clock,
    ) -> Element<'node, RainOutlookMessage> {
        match self.rain_forecast(config) {
            Some(forecast) => status_glyph(
                forecast.glyph(),
                forecast.status_look(clock),
                config.theme.font.icon_size_px,
            ),
            None => status_glyph(
                RAIN_FALLBACK_GLYPH,
                StatusLook::default(),
                config.theme.font.icon_size_px,
            ),
        }
    }

    fn value_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, RainOutlookMessage> {
        self.value().view(config, |outlook| {
            let label = outlook
                .rain_forecast(config)
                .and_then(|forecast| forecast.label_text(clock, config.calendar.locale));
            match label {
                Some(label) if !label.is_empty() => panel_text(&config.theme.font, label).into(),
                Some(_) | None => Space::new().into(),
            }
        })
    }

    fn raised_alert(
        &self,
        config: &Config,
        clock: Clock,
        parent_state: &GroupState,
    ) -> NodeAction<RainOutlookMessage> {
        match self.rain_forecast(config) {
            Some(forecast) => self.state.raised(
                forecast.alert(clock, config.calendar.locale),
                &self.name(),
                config,
                clock,
                parent_state,
            ),
            None => NodeAction::None,
        }
    }
}

impl PanelNode for RainOutlook {
    type Message = RainOutlookMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, RainOutlookMessage> {
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config, clock))
                    .value(self.value_view(config, clock))
                    .toggles(self.state.toggles(config, parent_state)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::PanelItem => PanelItem::new(self.icon_view(config, clock))
                .value(self.value_view(config, clock))
                .view(&self.state, parent_state, config),
            DrawPlacement::Handle(_) => self.value_view(config, clock),
        }
    }

    fn update(
        &mut self,
        message: RainOutlookMessage,
        config: &Config,
        clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<RainOutlookMessage> {
        match message {
            RainOutlookMessage::Rain(delivery) => {
                self.rain.receive(delivery, clock);
                self.raised_alert(config, clock, parent_state)
            }
            RainOutlookMessage::PrecipitationModel(delivery) => {
                self.precipitation_model.receive(delivery, clock);
                self.raised_alert(config, clock, parent_state)
            }
            RainOutlookMessage::State(message) => self.state.update(message, parent_state),
        }
    }
}

impl CardedNode for RainOutlook {
    fn name(&self) -> NodeName {
        NodeName::fixed(RAIN_INDICATOR_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = 'sections: {
            let Some(forecast) = self.rain_forecast(config) else {
                let radar_sections = self
                    .rain
                    .sections_described_by(|snapshot| rain_hover_card(snapshot, clock));
                if radar_sections.is_empty() {
                    break 'sections self.precipitation_model.sections_described_by(|snapshot| {
                        precipitation_model_hover_card(snapshot, clock)
                    });
                }
                break 'sections radar_sections;
            };
            let forecast_sections = forecast.hover_card(clock);
            let forecast_card = match forecast.sources {
                RainSources::Model(_) => {
                    self.precipitation_model.hover_card_with(forecast_sections)
                }
                RainSources::RadarAndModel { .. } | RainSources::Radar(_) => {
                    self.rain.hover_card_with(forecast_sections)
                }
            };
            let radar_failure = self
                .rain
                .failure()
                .map(|_| self.rain.hover_card_with(Vec::new()));
            forecast_card
                .into_iter()
                .chain(radar_failure.into_iter().flatten())
                .collect()
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
