use std::sync::Arc;

use corredo::engagement::Engagement;
use situo_client::LocationUpdate;
use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, NodeValue};
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;
mod allergen_levels;
mod pollen;
pub mod rain;
pub mod temperature;
mod weather_feeds;
mod weather_location;
mod weather_rows;
pub mod wind;

use corredo::{
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis},
    theming::text_color,
};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_panel_nodes::group_indicators::node_tree::{
    AlertDeclaration, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
    PanelItem, PanelNode, PinState, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    Source,
    weather::{
        open_meteo_pollen::Pollen, open_meteo_temperature::Temperature, open_meteo_wind::Wind,
    },
};
use sottomano_toml_config::Config;

use self::{
    allergen_levels::{AllergenLevels, AllergenLevelsMessage},
    pollen::PollenSource,
    rain::rain_outlook::{RainOutlook, RainOutlookMessage},
    temperature::{OutsideTemperature, OutsideTemperatureMessage},
    weather_location::WeatherLocation,
    wind::{WindForce, WindForceMessage},
};

pub struct WeatherGroup {
    pub location: LatestSourceValue<LocationUpdate>,
    pub pollen: LatestSourceValue<Pollen>,
    pub weather_location: WeatherLocation,
    pub outside_temperature: OutsideTemperature,
    pub rain_outlook: RainOutlook,
    pub wind_force: WindForce,
    pub allergen_levels: AllergenLevels,
    pub pollen_source: PollenSource,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum WeatherMessage {
    Location(Result<Arc<LocationUpdate>, <LocationUpdate as Source>::SourceError>),
    Pollen(Result<Arc<Pollen>, <Pollen as Source>::SourceError>),
    WeatherLocation(NodeStateMessage),
    OutsideTemperature(OutsideTemperatureMessage),
    RainOutlook(RainOutlookMessage),
    WindForce(WindForceMessage),
    AllergenLevels(AllergenLevelsMessage),
    PollenSource(NodeStateMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for WeatherMessage {
    fn from(message: NodeStateMessage) -> Self {
        WeatherMessage::State(message)
    }
}

impl Default for WeatherGroup {
    fn default() -> Self {
        let state = GroupState {
            alerting: AlertDeclaration::Declared,
            ..GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Weather))
        };
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        let alerting_state = |name| IndicatorState {
            alerting: AlertDeclaration::Declared,
            ..row_state(name)
        };
        Self {
            system_bus: BusLink::Disconnected,
            location: LatestSourceValue::default(),
            pollen: LatestSourceValue::default(),
            weather_location: WeatherLocation {
                state: row_state(LocationUpdate::NAME),
            },
            outside_temperature: OutsideTemperature {
                temperature: LatestSourceValue::default(),
                state: row_state(Temperature::NAME),
            },
            rain_outlook: RainOutlook {
                rain: LatestSourceValue::default(),
                precipitation_model: LatestSourceValue::default(),
                state: alerting_state("Rain"),
            },
            wind_force: WindForce {
                wind: LatestSourceValue::default(),
                state: alerting_state(Wind::NAME),
            },
            allergen_levels: AllergenLevels::new(state.identity.clone()),
            pollen_source: PollenSource {
                state: row_state(Pollen::NAME),
            },
            state,
        }
    }
}

impl WeatherGroup {
    fn headline_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
    ) -> Element<'node, WeatherMessage> {
        self.outside_temperature
            .view(config, clock, place, (), &self.state)
            .map(WeatherMessage::OutsideTemperature)
    }

    fn forward_to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WeatherMessage> {
        NodeAction::Batch(
            [
                self.weather_location
                    .update(message.clone(), config, clock, &self.state)
                    .map(WeatherMessage::WeatherLocation),
                self.outside_temperature
                    .update(
                        OutsideTemperatureMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(WeatherMessage::OutsideTemperature),
                self.rain_outlook
                    .update(
                        RainOutlookMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(WeatherMessage::RainOutlook),
                self.wind_force
                    .update(
                        WindForceMessage::State(message.clone()),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(WeatherMessage::WindForce),
                self.pollen_source
                    .update(message.clone(), config, clock, &self.state)
                    .map(WeatherMessage::PollenSource),
            ]
            .into_iter()
            .chain([self
                .allergen_levels
                .update(
                    AllergenLevelsMessage::State(message.clone()),
                    config,
                    clock,
                    &self.state,
                )
                .map(WeatherMessage::AllergenLevels)])
            .collect(),
        )
    }

    #[must_use]
    pub fn presence_of_pollen_source(&self) -> Presence {
        let pollen = &self.pollen;
        match NodeValue::from(pollen) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }

    #[must_use]
    pub fn presence_of_weather_location(&self) -> Presence {
        let location = &self.location;
        match NodeValue::from(location) {
            NodeValue::Missing(cause) => cause.presence(),
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }
}

impl PanelNode for WeatherGroup {
    type Message = WeatherMessage;
    type FromParent<'parent> = ();
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        _from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, WeatherMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, WeatherMessage> {
            IconGlyph::from(Phosphor::Umbrella(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match placement {
            DrawPlacement::MenuHeader(layout) | DrawPlacement::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        DrawPlacement::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            DrawPlacement::Handle(_) => row![
                self.outside_temperature.icon_view(config),
                self.headline_view(config, clock, DrawPlacement::Handle(Engagement::default()))
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            DrawPlacement::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(self.outside_temperature.icon_view(config))
                        .value(self.headline_view(
                            config,
                            clock,
                            DrawPlacement::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.weather_location.state.effective_pin(&self.state)
                            == PinState::Pinned
                            && self.presence_of_weather_location() == Presence::Listed)
                            .then(|| {
                                self.weather_location
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.location,
                                        &self.state,
                                    )
                                    .map(WeatherMessage::WeatherLocation)
                            }),
                        (self.outside_temperature.state.effective_pin(&self.state)
                            == PinState::Pinned)
                            .then(|| {
                                self.outside_temperature
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(WeatherMessage::OutsideTemperature)
                            }),
                        (self.rain_outlook.state.effective_pin(&self.state) == PinState::Pinned
                            && self.rain_outlook.presence() == Presence::Listed)
                            .then(|| {
                                self.rain_outlook
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(WeatherMessage::RainOutlook)
                            }),
                        (self.wind_force.state.effective_pin(&self.state) == PinState::Pinned)
                            .then(|| {
                                self.wind_force
                                    .view(config, clock, DrawPlacement::PanelItem, (), &self.state)
                                    .map(WeatherMessage::WindForce)
                            }),
                        Some(
                            self.allergen_levels
                                .view(
                                    config,
                                    clock,
                                    DrawPlacement::PanelItem,
                                    &self.pollen,
                                    &self.state,
                                )
                                .map(WeatherMessage::AllergenLevels),
                        ),
                        (self.pollen_source.state.effective_pin(&self.state) == PinState::Pinned
                            && self.presence_of_pollen_source() == Presence::Listed)
                            .then(|| {
                                self.pollen_source
                                    .view(
                                        config,
                                        clock,
                                        DrawPlacement::PanelItem,
                                        &self.pollen,
                                        &self.state,
                                    )
                                    .map(WeatherMessage::PollenSource)
                            }),
                    ]
                    .into_iter()
                    .flatten(),
                ))
            .align_y(Alignment::Center)
            .into(),
        }
    }

    fn update(
        &mut self,
        message: WeatherMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<WeatherMessage> {
        match message {
            WeatherMessage::Location(delivery) => {
                self.location.receive_pushed(delivery);
                NodeAction::None
            }
            WeatherMessage::Pollen(delivery) => {
                self.pollen.receive_polled(delivery, clock);
                let airborne = self
                    .pollen
                    .get()
                    .into_iter()
                    .flat_map(|pollen| pollen.airborne().cloned())
                    .collect();
                self.allergen_levels
                    .update(
                        AllergenLevelsMessage::Airborne(airborne),
                        config,
                        clock,
                        &self.state,
                    )
                    .map(WeatherMessage::AllergenLevels)
            }
            WeatherMessage::WeatherLocation(message) => self
                .weather_location
                .update(message, config, clock, &self.state)
                .map(WeatherMessage::WeatherLocation),
            WeatherMessage::OutsideTemperature(message) => self
                .outside_temperature
                .update(message, config, clock, &self.state)
                .map(WeatherMessage::OutsideTemperature),
            WeatherMessage::RainOutlook(message) => self
                .rain_outlook
                .update(message, config, clock, &self.state)
                .map(WeatherMessage::RainOutlook),
            WeatherMessage::WindForce(message) => self
                .wind_force
                .update(message, config, clock, &self.state)
                .map(WeatherMessage::WindForce),
            WeatherMessage::AllergenLevels(message) => self
                .allergen_levels
                .update(message, config, clock, &self.state)
                .map(WeatherMessage::AllergenLevels),
            WeatherMessage::PollenSource(message) => self
                .pollen_source
                .update(message, config, clock, &self.state)
                .map(WeatherMessage::PollenSource),
            WeatherMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                self.system_bus.adopt(&message);

                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![
                    restored,
                    self.forward_to_rows(&message, config, clock),
                ])
            }
            WeatherMessage::State(message) => {
                self.system_bus.adopt(&message);

                let changed = self.state.update(message);
                NodeAction::Batch(vec![
                    changed,
                    self.forward_to_rows(&NodeStateMessage::GroupChanged, config, clock),
                ])
            }
        }
    }

    fn subscription(
        &self,
        _config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<WeatherMessage> {
        self.feeds()
    }
}
