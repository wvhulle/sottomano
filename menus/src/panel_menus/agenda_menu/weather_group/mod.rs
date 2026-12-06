mod weather_row;
use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_readings::SnapshotSource;
use sottomano_toml_config::Config;

use self::weather_row::WeatherRow;
use crate::{
    group_indicators::{
        group_indicator::IndicatorRefresh,
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
            source_node::SourceNode,
        },
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::agenda_menu::weather_group::temperature_indicator::temperature_indicator,
};

mod pollen_indicator;
mod rain_indicator;
mod temperature_indicator;
mod wind_indicator;

use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, own_bus_snapshot_subscription, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::phosphor::{Phosphor, Weight},
};
use sottomano_system_readings::{
    SnapshotDelivery,
    system_protocol_clients::dbus_desktop_buses::{DesktopBuses, OnBus},
    weather::{
        buienradar_rain::Rain,
        open_meteo_pollen::Pollen,
        open_meteo_precipitation_model::PrecipitationModel,
        open_meteo_temperature::Temperature,
        open_meteo_wind::Wind,
        situo_location_fix::{ForecastGrid, Location},
    },
};

use crate::{
    group_indicators::{group_indicator::GroupIndicator, subscribed_snapshot::SubscribedSnapshot},
    panel_menus::menu_routing::PanelMenusMessage,
};

const WEATHER_GLYPH: Phosphor = Phosphor::CloudSun(Weight::Regular);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherSource {
    Temperature,
    Wind,
    Rain,
    Pollen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeatherBusRequest {
    Refresh(WeatherSource),
}

#[derive(Debug, Clone, Copy)]
pub enum WeatherInteraction {
    OnBuses(WeatherBusRequest),
}

#[derive(Default)]
pub struct WeatherGroup {
    temperature: SubscribedSnapshot<Temperature>,
    wind: SubscribedSnapshot<Wind>,
    rain: SubscribedSnapshot<Rain>,
    precipitation_model: SubscribedSnapshot<PrecipitationModel>,
    pollen: SubscribedSnapshot<Pollen>,
    location: SubscribedSnapshot<Location>,
}

#[derive(Debug)]
pub enum WeatherMessage {
    Temperature(SnapshotDelivery<Temperature>),
    Wind(SnapshotDelivery<Wind>),
    Rain(SnapshotDelivery<Rain>),
    PrecipitationModel(SnapshotDelivery<PrecipitationModel>),
    Pollen(SnapshotDelivery<Pollen>),
    Location(SnapshotDelivery<Location>),
}

impl WeatherGroup {
    pub fn subscription(&self, buses: Option<&DesktopBuses>) -> Subscription<WeatherMessage> {
        let location = snapshot_subscription::<Location>(()).map(WeatherMessage::Location);
        let (Some(here), Some(buses)) = (self.location.get(), buses) else {
            return location;
        };
        let online_on = |forecast_grid| OnBus {
            buses: buses.clone(),
            inputs: here.position_on(forecast_grid),
        };
        Subscription::batch([
            location,
            snapshot_subscription::<Temperature>(online_on(ForecastGrid::OpenMeteo))
                .map(WeatherMessage::Temperature),
            snapshot_subscription::<Rain>(online_on(ForecastGrid::Buienradar))
                .map(WeatherMessage::Rain),
            snapshot_subscription::<PrecipitationModel>(online_on(ForecastGrid::OpenMeteo))
                .map(WeatherMessage::PrecipitationModel),
        ])
    }

    pub fn update(&mut self, msg: WeatherMessage, clock: Clock) -> Task<WeatherMessage> {
        match msg {
            WeatherMessage::Temperature(sample) => self.temperature.receive(sample, clock),
            WeatherMessage::Wind(sample) => self.wind.receive(sample, clock),
            WeatherMessage::Rain(sample) => self.rain.receive(sample, clock),
            WeatherMessage::PrecipitationModel(sample) => {
                self.precipitation_model.receive(sample, clock);
            }
            WeatherMessage::Pollen(sample) => self.pollen.receive(sample, clock),
            WeatherMessage::Location(sample) => {
                self.location.receive(sample, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: WeatherInteraction) -> Task<WeatherMessage> {
        match interaction {
            WeatherInteraction::OnBuses(_) => {}
        }
        Task::none()
    }

    pub fn on_buses(
        &self,
        request: WeatherBusRequest,
        buses: &DesktopBuses,
    ) -> Task<WeatherMessage> {
        let WeatherBusRequest::Refresh(source) = request;
        let Some(here) = self.location.get() else {
            return first_delivery::<Location>(()).map(WeatherMessage::Location);
        };
        let online_on = |forecast_grid| OnBus {
            buses: buses.clone(),
            inputs: here.position_on(forecast_grid),
        };
        match source {
            WeatherSource::Temperature => {
                first_delivery::<Temperature>(online_on(ForecastGrid::OpenMeteo))
                    .map(WeatherMessage::Temperature)
            }
            WeatherSource::Wind => {
                first_delivery::<Wind>(online_on(ForecastGrid::OpenMeteo)).map(WeatherMessage::Wind)
            }
            WeatherSource::Rain => Task::batch([
                first_delivery::<Rain>(online_on(ForecastGrid::Buienradar))
                    .map(WeatherMessage::Rain),
                first_delivery::<PrecipitationModel>(online_on(ForecastGrid::OpenMeteo))
                    .map(WeatherMessage::PrecipitationModel),
            ]),
            WeatherSource::Pollen => first_delivery::<Pollen>(online_on(ForecastGrid::OpenMeteo))
                .map(WeatherMessage::Pollen),
        }
    }

    fn temperature_headline(&self) -> GroupIndicator<'_> {
        self.wired_temperature_indicator(self.temperature.indicator(
            |held_snapshot| temperature_indicator(held_snapshot),
            WEATHER_GLYPH.into(),
        ))
        .with_headline_glyph(Phosphor::Umbrella(Weight::Regular).into())
    }

    fn weather_rows<'view>(
        &'view self,
        config: &'view Config,
        clock: Clock,
    ) -> Vec<GroupIndicator<'view>> {
        if self.location.get().is_none() {
            return self
                .location
                .indicator_rows(|_| Vec::new(), WEATHER_GLYPH.into());
        }
        [
            self.temperature_indicator_rows(),
            self.rain_rows(config, clock),
            self.wind_rows(),
            self.pollen_rows(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

fn refresh_online(source: WeatherSource) -> WeatherInteraction {
    WeatherInteraction::OnBuses(WeatherBusRequest::Refresh(source))
}

#[derive(Clone, Copy)]
pub struct WeatherGroupNode<'model> {
    pub weather: &'model WeatherGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> WeatherGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Weather)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Weather.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Weather,
            self.weather.temperature_headline(),
        )
    }
}

impl<'model> PanelNode<'model> for WeatherGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let weather = self.weather;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        weather
            .weather_rows(self.config, clock)
            .into_iter()
            .map(|indicator| Box::new(WeatherRow { group, indicator }) as BoxedNode<'model>)
            .chain([
                Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(self.key()),
                        source: Wind::NAME,
                    },
                    liveness: Liveness::Pinned,
                    subscribe: move || {
                        let Some(here) = group.weather.location.get() else {
                            return Subscription::none();
                        };
                        own_bus_snapshot_subscription::<Wind, _>(
                            here.position_on(ForecastGrid::OpenMeteo),
                            |buses, inputs| OnBus { buses, inputs },
                        )
                        .map(WeatherMessage::Wind)
                        .map(PanelMenusMessage::from)
                    },
                }) as BoxedNode<'model>,
                Box::new(SourceNode {
                    key: NodeKey::Source {
                        owner: Box::new(self.key()),
                        source: Pollen::NAME,
                    },
                    liveness: Liveness::Pinned,
                    subscribe: move || {
                        let Some(here) = group.weather.location.get() else {
                            return Subscription::none();
                        };
                        own_bus_snapshot_subscription::<Pollen, _>(
                            here.position_on(ForecastGrid::OpenMeteo),
                            |buses, inputs| OnBus { buses, inputs },
                        )
                        .map(WeatherMessage::Pollen)
                        .map(PanelMenusMessage::from)
                    },
                }) as BoxedNode<'model>,
            ])
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
