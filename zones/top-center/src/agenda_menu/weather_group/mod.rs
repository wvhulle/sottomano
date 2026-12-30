use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, DrawPlacement, GroupHeadline, GroupNode, GroupState, IndicatorNode,
    KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage, Presence,
    group_state_changed, panel_node::PanelNode, toasting_indicator,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::shown_hover_card::AlertWatch, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::weather_indicators::WeatherIndicatorKey,
    menu_handles::menu_group_keys::AgendaGroupKey,
};
use sottomano_system_readings::{
    Source,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
    weather::{
        buienradar_rain::{Rain, RainSource},
        open_meteo_pollen::{Allergen, Pollen, PollenForecastSource},
        open_meteo_precipitation_model::{PrecipitationModel, PrecipitationModelSource},
        open_meteo_temperature::{OutdoorTemperatureSource, Temperature},
        open_meteo_wind::{Wind, WindSource},
        situo_location_fix::LocationUpdateSource,
    },
};
use sottomano_toml_config::Config;

use self::{
    pollen::{AllergenLevel, PollenSource},
    rain::rain_outlook::RainOutlook,
    temperature::OutsideTemperature,
    weather_location::WeatherLocation,
    wind::WindForce,
};
use crate::agenda_menu::{AgendaInput, AgendaMenu, menu_routing::AgendaMenuMessage};

mod pollen;
pub mod rain;
pub mod temperature;
mod weather_feeds;
mod weather_location;
pub mod wind;

pub struct WeatherGroup {
    pub pollen: LatestSourceValue<PollenForecastSource>,
    pub indicators: BTreeMap<WeatherIndicatorKey, Box<dyn IndicatorNode<WeatherGroup>>>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Clone, Copy)]
pub struct WeatherInput<'parent> {
    pub location: &'parent LatestSourceValue<LocationUpdateSource>,
    pub pollen: &'parent LatestSourceValue<PollenForecastSource>,
    pub group_state: &'parent GroupState,
    pub clock: Clock,
}

#[derive(Debug, Clone)]
pub enum WeatherIndicatorMessage {
    Temperature(Result<Temperature, <OutdoorTemperatureSource as Source>::SourceError>),
    Rain(Result<Rain, <RainSource as Source>::SourceError>),
    PrecipitationModel(
        Result<PrecipitationModel, <PrecipitationModelSource as Source>::SourceError>,
    ),
    Wind(Result<Wind, <WindSource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum WeatherMessage {
    Pollen(Result<Pollen, <PollenForecastSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<WeatherIndicatorKey, WeatherIndicatorMessage>),
    State(NodeStateMessage),
}

fn presence_once_located(input: WeatherInput<'_>, presence: Presence) -> Presence {
    match input.location.get() {
        Some(_) => presence,
        None => Presence::Unlisted,
    }
}

impl From<KeyedChildEvent<WeatherIndicatorKey, WeatherIndicatorMessage>> for WeatherMessage {
    fn from(event: KeyedChildEvent<WeatherIndicatorKey, WeatherIndicatorMessage>) -> Self {
        WeatherMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for WeatherMessage {
    fn from(message: NodeStateMessage) -> Self {
        WeatherMessage::State(message)
    }
}

impl Index<WeatherIndicatorKey> for WeatherGroup {
    type Output = dyn IndicatorNode<WeatherGroup>;

    fn index(&self, key: WeatherIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for WeatherGroup {
    type ChildKey = WeatherIndicatorKey;
    type Child = dyn IndicatorNode<WeatherGroup>;
    type ChildMessage = WeatherIndicatorMessage;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherMessage;

    fn child_keys(&self) -> impl Iterator<Item = WeatherIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for WeatherGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Weather.title())
    }
}

impl Default for WeatherGroup {
    fn default() -> Self {
        let state = GroupState::default();
        Self {
            system_bus: BusLink::Connecting,
            pollen: LatestSourceValue::default(),
            indicators: {
                let indicators: [(WeatherIndicatorKey, Box<dyn IndicatorNode<WeatherGroup>>); 11] = [
                    (
                        WeatherIndicatorKey::WeatherLocation,
                        Box::new(WeatherLocation::default()),
                    ),
                    (
                        WeatherIndicatorKey::OutsideTemperature,
                        Box::new(OutsideTemperature::default()),
                    ),
                    (
                        WeatherIndicatorKey::RainOutlook,
                        toasting_indicator(AlertWatch::Unwatched, RainOutlook::default()),
                    ),
                    (
                        WeatherIndicatorKey::WindForce,
                        Box::new(WindForce::default()),
                    ),
                    (
                        WeatherIndicatorKey::Allergen(Allergen::Alder),
                        Box::new(AllergenLevel::from(Allergen::Alder)),
                    ),
                    (
                        WeatherIndicatorKey::Allergen(Allergen::Birch),
                        Box::new(AllergenLevel::from(Allergen::Birch)),
                    ),
                    (
                        WeatherIndicatorKey::Allergen(Allergen::Grass),
                        Box::new(AllergenLevel::from(Allergen::Grass)),
                    ),
                    (
                        WeatherIndicatorKey::Allergen(Allergen::Mugwort),
                        Box::new(AllergenLevel::from(Allergen::Mugwort)),
                    ),
                    (
                        WeatherIndicatorKey::Allergen(Allergen::Olive),
                        Box::new(AllergenLevel::from(Allergen::Olive)),
                    ),
                    (
                        WeatherIndicatorKey::Allergen(Allergen::Ragweed),
                        Box::new(AllergenLevel::from(Allergen::Ragweed)),
                    ),
                    (
                        WeatherIndicatorKey::PollenSource,
                        Box::new(PollenSource::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl GroupNode for WeatherGroup {
    type Parent = AgendaMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: AgendaInput<'node>) -> WeatherInput<'node> {
        WeatherInput {
            location: input.location,
            pollen: &self.pollen,
            group_state: &self.state,
            clock: input.clock,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Umbrella(Weight::Regular).into()
    }

    fn headline<'node>(
        &'node self,
        input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        let icon = match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => {
                self[WeatherIndicatorKey::OutsideTemperature].headline_icon(
                    WeatherIndicatorKey::OutsideTemperature,
                    input,
                    config,
                    clock,
                )
            }
            DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
        };
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: self[WeatherIndicatorKey::OutsideTemperature].headline_value(
                WeatherIndicatorKey::OutsideTemperature,
                input,
                config,
                clock,
            ),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: AgendaInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[WeatherIndicatorKey::OutsideTemperature].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        group_key: &AgendaGroupKey,
        message: WeatherMessage,
        input: AgendaInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<WeatherMessage> {
        let location = input.location;
        match message {
            WeatherMessage::Pollen(delivery) => {
                self.pollen.receive(delivery, clock);
                let input = WeatherInput {
                    location,
                    pollen: &self.pollen,
                    group_state: &self.state,
                    clock,
                };
                Self::readings_changed(
                    &mut self.indicators,
                    |_key| true,
                    input,
                    group_key,
                    config,
                    clock,
                )
            }
            WeatherMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = WeatherInput {
                    location,
                    pollen: &self.pollen,
                    group_state: &self.state,
                    clock,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            WeatherMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        input: AgendaInput<'_>,
        _config: &Config,
    ) -> Subscription<WeatherMessage> {
        self.weather_feeds(input.location)
    }
}

impl From<KeyedGroupMessage<AgendaGroupKey, WeatherMessage>> for AgendaMenuMessage {
    fn from(keyed: KeyedGroupMessage<AgendaGroupKey, WeatherMessage>) -> Self {
        AgendaMenuMessage::Weather(keyed.message)
    }
}

impl TryFrom<AgendaMenuMessage> for WeatherMessage {
    type Error = AgendaMenuMessage;

    fn try_from(message: AgendaMenuMessage) -> Result<Self, AgendaMenuMessage> {
        match message {
            AgendaMenuMessage::Weather(message) => Ok(message),
            other => Err(other),
        }
    }
}
