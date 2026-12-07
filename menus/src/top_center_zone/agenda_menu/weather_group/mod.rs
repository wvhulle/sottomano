use corredo::engagement::Engagement;
use situo_client::LocationUpdate;
use sottomano_system_readings::system_protocol_clients::dbus_desktop_buses::SystemBus;

use crate::group_indicators::node_tree::{BusLink, HoverCarded, NodeValue, PlacedReading};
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
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotFetch, SnapshotSource,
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
use crate::group_indicators::{
    node_tree::{
        AlertDeclaration, GroupState, IndicatorState, NodeAction, NodePlace, NodeStateMessage,
        PanelItem, PanelNode, PinState, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

pub struct WeatherGroup {
    pub location: SubscribedSnapshot<LocationUpdate>,
    pub pollen: SubscribedSnapshot<Pollen>,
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
    Location(SnapshotFetch<LocationUpdate>),
    Pollen(SnapshotFetch<Pollen>),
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
            location: SubscribedSnapshot::default(),
            pollen: SubscribedSnapshot::default(),
            weather_location: WeatherLocation {
                state: row_state(LocationUpdate::NAME),
            },
            outside_temperature: OutsideTemperature {
                temperature: SubscribedSnapshot::default(),
                state: row_state(Temperature::NAME),
            },
            rain_outlook: RainOutlook {
                rain: SubscribedSnapshot::default(),
                precipitation_model: SubscribedSnapshot::default(),
                state: alerting_state("Rain"),
            },
            wind_force: WindForce {
                wind: SubscribedSnapshot::default(),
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
        place: NodePlace,
    ) -> Element<'node, WeatherMessage> {
        self.outside_temperature
            .view(config, clock, place)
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
                    .update(message.clone(), config, clock)
                    .map(WeatherMessage::WeatherLocation),
                self.outside_temperature
                    .update(
                        OutsideTemperatureMessage::State(message.clone()),
                        config,
                        clock,
                    )
                    .map(WeatherMessage::OutsideTemperature),
                self.rain_outlook
                    .update(RainOutlookMessage::State(message.clone()), config, clock)
                    .map(WeatherMessage::RainOutlook),
                self.wind_force
                    .update(WindForceMessage::State(message.clone()), config, clock)
                    .map(WeatherMessage::WindForce),
                self.pollen_source
                    .update(message.clone(), config, clock)
                    .map(WeatherMessage::PollenSource),
            ]
            .into_iter()
            .chain([self
                .allergen_levels
                .update(AllergenLevelsMessage::State(message.clone()), config, clock)
                .map(WeatherMessage::AllergenLevels)])
            .collect(),
        )
    }

    pub(crate) fn presence_of_pollen_source(&self) -> Presence {
        let pollen = &self.pollen;
        match NodeValue::from(pollen) {
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }

    pub(crate) fn presence_of_weather_location(&self) -> Presence {
        let location = &self.location;
        match NodeValue::from(location) {
            NodeValue::Missing(cause) => cause.presence,
            NodeValue::Fresh(_) | NodeValue::Stale(_) | NodeValue::Valueless => Presence::Unlisted,
        }
    }
}

impl PanelNode for WeatherGroup {
    type Message = WeatherMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, WeatherMessage> {
        fn icon_view<'node>(config: &Config) -> Element<'node, WeatherMessage> {
            IconGlyph::from(Phosphor::Umbrella(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color)
        }

        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| icon_view(config))
                    .value(self.headline_view(
                        config,
                        clock,
                        NodePlace::Handle(Engagement::default()),
                    ))
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::Handle(_) => row![
                self.outside_temperature.icon_view(config),
                self.headline_view(config, clock, NodePlace::Handle(Engagement::default()))
            ]
            .spacing(config.theme.spacing.item_gap)
            .align_y(Alignment::Center)
            .into(),
            NodePlace::PanelItem => row((self.state.pin == PinState::Pinned)
                .then(|| {
                    PanelItem::new(self.outside_temperature.icon_view(config))
                        .value(self.headline_view(
                            config,
                            clock,
                            NodePlace::Handle(Engagement::default()),
                        ))
                        .group_view(&self.state, config)
                })
                .into_iter()
                .chain(
                    [
                        (self.weather_location.state.effective_pin() == PinState::Pinned
                            && self.presence_of_weather_location() == Presence::Listed)
                            .then(|| {
                                self.weather_location
                                    .view(
                                        config,
                                        clock,
                                        PlacedReading {
                                            reading: &self.location,
                                            place: NodePlace::PanelItem,
                                        },
                                    )
                                    .map(WeatherMessage::WeatherLocation)
                            }),
                        (self.outside_temperature.state.effective_pin() == PinState::Pinned).then(
                            || {
                                self.outside_temperature
                                    .view(config, clock, NodePlace::PanelItem)
                                    .map(WeatherMessage::OutsideTemperature)
                            },
                        ),
                        (self.rain_outlook.state.effective_pin() == PinState::Pinned
                            && self.rain_outlook.presence() == Presence::Listed)
                            .then(|| {
                                self.rain_outlook
                                    .view(config, clock, NodePlace::PanelItem)
                                    .map(WeatherMessage::RainOutlook)
                            }),
                        (self.wind_force.state.effective_pin() == PinState::Pinned).then(|| {
                            self.wind_force
                                .view(config, clock, NodePlace::PanelItem)
                                .map(WeatherMessage::WindForce)
                        }),
                        Some(
                            self.allergen_levels
                                .view(
                                    config,
                                    clock,
                                    PlacedReading {
                                        reading: &self.pollen,
                                        place: NodePlace::PanelItem,
                                    },
                                )
                                .map(WeatherMessage::AllergenLevels),
                        ),
                        (self.pollen_source.state.effective_pin() == PinState::Pinned
                            && self.presence_of_pollen_source() == Presence::Listed)
                            .then(|| {
                                self.pollen_source
                                    .view(
                                        config,
                                        clock,
                                        PlacedReading {
                                            reading: &self.pollen,
                                            place: NodePlace::PanelItem,
                                        },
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
    ) -> NodeAction<WeatherMessage> {
        match message {
            WeatherMessage::Location(delivery) => {
                self.location.receive(delivery, clock);
                NodeAction::None
            }
            WeatherMessage::Pollen(delivery) => {
                self.pollen.receive(delivery, clock);
                let airborne = self
                    .pollen
                    .get()
                    .into_iter()
                    .flat_map(|pollen| pollen.airborne().cloned())
                    .collect();
                self.allergen_levels
                    .update(AllergenLevelsMessage::Airborne(airborne), config, clock)
                    .map(WeatherMessage::AllergenLevels)
            }
            WeatherMessage::WeatherLocation(message) => self
                .weather_location
                .update(message, config, clock)
                .map(WeatherMessage::WeatherLocation),
            WeatherMessage::OutsideTemperature(message) => self
                .outside_temperature
                .update(message, config, clock)
                .map(WeatherMessage::OutsideTemperature),
            WeatherMessage::RainOutlook(message) => self
                .rain_outlook
                .update(message, config, clock)
                .map(WeatherMessage::RainOutlook),
            WeatherMessage::WindForce(message) => self
                .wind_force
                .update(message, config, clock)
                .map(WeatherMessage::WindForce),
            WeatherMessage::AllergenLevels(message) => self
                .allergen_levels
                .update(message, config, clock)
                .map(WeatherMessage::AllergenLevels),
            WeatherMessage::PollenSource(message) => self
                .pollen_source
                .update(message, config, clock)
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
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.forward_to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, _config: &Config) -> Subscription<WeatherMessage> {
        self.feeds()
    }
}
