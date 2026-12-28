use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage, Presence, panel_node::PanelNode,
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
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::weather_indicators::WeatherIndicatorKey,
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

mod pollen;
pub mod rain;
pub mod temperature;
mod weather_feeds;
mod weather_location;
pub mod wind;

pub struct WeatherGroup {
    pub pollen: LatestSourceValue<PollenForecastSource>,
    pub indicators: ChildNodes<WeatherGroup>,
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
    LocationRenewed,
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
        &self.indicators[key]
    }
}

impl PanelNode for WeatherGroup {
    type ChildKey = WeatherIndicatorKey;
    type Child = dyn IndicatorNode<WeatherGroup>;
    type ChildMessage = WeatherIndicatorMessage;
    type ChildInput<'parent> = WeatherInput<'parent>;
    type Message = WeatherMessage;

    fn child_keys(&self) -> impl Iterator<Item = WeatherIndicatorKey> {
        self.indicators.entries.keys().cloned()
    }
}

impl Display for WeatherGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Weather.title())
    }
}

impl Default for WeatherGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Weather));
        Self {
            system_bus: BusLink::Connecting,
            pollen: LatestSourceValue::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    WeatherIndicatorKey::WeatherLocation,
                    WeatherLocation::default(),
                )
                .quiet(
                    &state,
                    WeatherIndicatorKey::OutsideTemperature,
                    OutsideTemperature::default(),
                )
                .toasting(
                    &state,
                    WeatherIndicatorKey::RainOutlook,
                    AlertWatch::Unwatched,
                    RainOutlook::default(),
                )
                .quiet(&state, WeatherIndicatorKey::WindForce, WindForce::default())
                .quiet(
                    &state,
                    WeatherIndicatorKey::Allergen(Allergen::Alder),
                    AllergenLevel::from(Allergen::Alder),
                )
                .quiet(
                    &state,
                    WeatherIndicatorKey::Allergen(Allergen::Birch),
                    AllergenLevel::from(Allergen::Birch),
                )
                .quiet(
                    &state,
                    WeatherIndicatorKey::Allergen(Allergen::Grass),
                    AllergenLevel::from(Allergen::Grass),
                )
                .quiet(
                    &state,
                    WeatherIndicatorKey::Allergen(Allergen::Mugwort),
                    AllergenLevel::from(Allergen::Mugwort),
                )
                .quiet(
                    &state,
                    WeatherIndicatorKey::Allergen(Allergen::Olive),
                    AllergenLevel::from(Allergen::Olive),
                )
                .quiet(
                    &state,
                    WeatherIndicatorKey::Allergen(Allergen::Ragweed),
                    AllergenLevel::from(Allergen::Ragweed),
                )
                .quiet(
                    &state,
                    WeatherIndicatorKey::PollenSource,
                    PollenSource::default(),
                ),
            state,
        }
    }
}

impl WeatherGroup {
    fn input<'node>(
        &'node self,
        location: &'node LatestSourceValue<LocationUpdateSource>,
        clock: Clock,
    ) -> WeatherInput<'node> {
        WeatherInput {
            location,
            pollen: &self.pollen,
            group_state: &self.state,
            clock,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        location: &'node LatestSourceValue<LocationUpdateSource>,
    ) -> Vec<MenuItem<'node, WeatherMessage>> {
        self.indicators.menu_rows(
            self.input(location, clock),
            &self.state,
            config,
            clock,
            layout,
        )
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
        location: &'node LatestSourceValue<LocationUpdateSource>,
    ) -> Element<'node, WeatherMessage> {
        let input = self.input(location, clock);
        let icon = match placement {
            DrawPlacement::PanelItem | DrawPlacement::Handle(_) => self.indicators.icon(
                WeatherIndicatorKey::OutsideTemperature,
                input,
                config,
                clock,
            ),
            DrawPlacement::GroupRow(_) | DrawPlacement::IndicatorRow(_) => {
                IconGlyph::from(Phosphor::Umbrella(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color)
            }
        };
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: self.indicators.value(
                    WeatherIndicatorKey::OutsideTemperature,
                    input,
                    config,
                    clock,
                ),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        config: &Config,
        clock: Clock,
        location: &LatestSourceValue<LocationUpdateSource>,
    ) -> CardOffer {
        let headline = NodeName::Named(WeatherIndicatorKey::OutsideTemperature.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            self.input(location, clock),
            config,
            clock,
        )
    }

    pub fn update(
        &mut self,
        message: WeatherMessage,
        config: &Config,
        clock: Clock,
        location: &LatestSourceValue<LocationUpdateSource>,
    ) -> NodeAction<WeatherMessage> {
        match message {
            WeatherMessage::LocationRenewed => NodeAction::None,
            WeatherMessage::Pollen(delivery) => {
                self.pollen.receive(delivery, clock);
                let input = WeatherInput {
                    location,
                    pollen: &self.pollen,
                    group_state: &self.state,
                    clock,
                };
                self.indicators
                    .all_readings_changed(input, &self.state, config, clock)
            }
            WeatherMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = WeatherInput {
                    location,
                    pollen: &self.pollen,
                    group_state: &self.state,
                    clock,
                };
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            WeatherMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
