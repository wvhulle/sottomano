use iced::Subscription;
use situo_client::GeoCoordinates;
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::OnBus,
    weather::{
        buienradar_rain::Rain,
        open_meteo_pollen::Pollen,
        open_meteo_precipitation_model::PrecipitationModel,
        open_meteo_temperature::Temperature,
        open_meteo_wind::Wind,
        situo_location_fix::{ForecastGrid, Location},
    },
};

use super::{
    WeatherGroup, WeatherMessage, rain::rain_outlook::RainOutlookMessage,
    temperature::OutsideTemperatureMessage, wind::WindForceMessage,
};
use crate::group_indicators::node_tree::{Liveness, NodeFeed};

fn while_live(
    liveness: Liveness,
    subscribe: impl FnOnce() -> Subscription<WeatherMessage>,
) -> Subscription<WeatherMessage> {
    match liveness {
        Liveness::Closed => Subscription::none(),
        Liveness::Open | Liveness::Pinned | Liveness::Watched => subscribe(),
    }
}

impl WeatherGroup {
    pub(super) fn feeds(&self) -> Subscription<WeatherMessage> {
        let location_feed = NodeFeed::on_bus::<Location, _>(
            &self.system_bus,
            |bus, ()| bus,
            WeatherMessage::Location,
        )
        .subscription();
        let Some(here) = self.location.get() else {
            return location_feed;
        };
        let open_meteo = here.position_on(ForecastGrid::OpenMeteo);
        let buienradar = here.position_on(ForecastGrid::Buienradar);
        let pollen_liveness = self
            .allergen_levels
            .levels
            .iter()
            .map(|allergen_level| allergen_level.state.liveness())
            .chain([self.pollen_source.state.liveness(), self.state.liveness()])
            .find(|liveness| *liveness != Liveness::Closed)
            .unwrap_or(Liveness::Closed);
        Subscription::batch([
            location_feed,
            while_live(self.outside_temperature.state.liveness(), || {
                NodeFeed::keyed_on_bus::<Temperature, _, GeoCoordinates>(
                    &self.system_bus,
                    open_meteo,
                    |bus, inputs| OnBus { bus, inputs },
                    |_position, delivery| {
                        WeatherMessage::OutsideTemperature(OutsideTemperatureMessage::Temperature(
                            delivery,
                        ))
                    },
                )
                .subscription()
            }),
            while_live(self.rain_outlook.state.liveness(), || {
                Subscription::batch([
                    NodeFeed::keyed_on_bus::<Rain, _, GeoCoordinates>(
                        &self.system_bus,
                        buienradar,
                        |bus, inputs| OnBus { bus, inputs },
                        |_position, delivery| {
                            WeatherMessage::RainOutlook(RainOutlookMessage::Rain(delivery))
                        },
                    )
                    .subscription(),
                    NodeFeed::keyed_on_bus::<PrecipitationModel, _, GeoCoordinates>(
                        &self.system_bus,
                        open_meteo,
                        |bus, inputs| OnBus { bus, inputs },
                        |_position, delivery| {
                            WeatherMessage::RainOutlook(RainOutlookMessage::PrecipitationModel(
                                delivery,
                            ))
                        },
                    )
                    .subscription(),
                ])
            }),
            while_live(self.wind_force.state.liveness(), || {
                NodeFeed::keyed_on_bus::<Wind, _, GeoCoordinates>(
                    &self.system_bus,
                    open_meteo,
                    |bus, inputs| OnBus { bus, inputs },
                    |_position, delivery| {
                        WeatherMessage::WindForce(WindForceMessage::Wind(delivery))
                    },
                )
                .subscription()
            }),
            while_live(pollen_liveness, || {
                NodeFeed::keyed_on_bus::<Pollen, _, GeoCoordinates>(
                    &self.system_bus,
                    open_meteo,
                    |bus, inputs| OnBus { bus, inputs },
                    |_position, delivery| WeatherMessage::Pollen(delivery),
                )
                .subscription()
            }),
        ])
    }
}
