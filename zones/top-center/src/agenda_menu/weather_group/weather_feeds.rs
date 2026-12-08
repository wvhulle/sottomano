use iced::Subscription;
use situo_client::{GeoCoordinates, LocationUpdate};
use sottomano_panel_nodes::group_indicators::node_tree::Liveness;
use sottomano_system_readings::{
    system_protocol_clients::dbus_desktop_buses::OnBus,
    weather::{
        buienradar_rain::Rain, open_meteo_pollen::Pollen,
        open_meteo_precipitation_model::PrecipitationModel, open_meteo_temperature::Temperature,
        open_meteo_wind::Wind, situo_location_fix::ForecastGrid,
    },
};

use super::{
    WeatherGroup, WeatherMessage, rain::rain_outlook::RainOutlookMessage,
    temperature::OutsideTemperatureMessage, wind::WindForceMessage,
};

fn while_live(
    liveness: Liveness,
    subscribe: impl FnOnce() -> Subscription<WeatherMessage>,
) -> Subscription<WeatherMessage> {
    match liveness {
        Liveness::Closed => Subscription::none(),
        Liveness::Open | Liveness::Shown => subscribe(),
    }
}

impl WeatherGroup {
    pub(super) fn feeds(&self) -> Subscription<WeatherMessage> {
        let location_feed = self
            .system_bus
            .snapshot_subscription::<LocationUpdate>(|bus| bus)
            .map(WeatherMessage::Location);
        let Some(here) = self.location.get() else {
            return location_feed;
        };
        let open_meteo = ForecastGrid::OpenMeteo.snapped(here.fix.position);
        let buienradar = ForecastGrid::Buienradar.snapped(here.fix.position);
        let pollen_liveness = self
            .allergen_levels
            .levels
            .iter()
            .map(|allergen_level| allergen_level.state.liveness(&self.state))
            .chain([
                self.pollen_source.state.liveness(&self.state),
                self.state.liveness(),
            ])
            .find(|liveness| *liveness != Liveness::Closed)
            .unwrap_or(Liveness::Closed);
        Subscription::batch([
            location_feed,
            while_live(self.outside_temperature.state.liveness(&self.state), || {
                self.system_bus
                    .keyed_snapshot_subscription::<Temperature, GeoCoordinates>(
                        open_meteo,
                        |bus, inputs| OnBus { bus, inputs },
                    )
                    .map(|(_position, delivery)| {
                        WeatherMessage::OutsideTemperature(OutsideTemperatureMessage::Temperature(
                            delivery,
                        ))
                    })
            }),
            while_live(self.rain_outlook.state.liveness(&self.state), || {
                Subscription::batch([
                    self.system_bus
                        .keyed_snapshot_subscription::<Rain, GeoCoordinates>(
                            buienradar,
                            |bus, inputs| OnBus { bus, inputs },
                        )
                        .map(|(_position, delivery)| {
                            WeatherMessage::RainOutlook(RainOutlookMessage::Rain(delivery))
                        }),
                    self.system_bus
                        .keyed_snapshot_subscription::<PrecipitationModel, GeoCoordinates>(
                            open_meteo,
                            |bus, inputs| OnBus { bus, inputs },
                        )
                        .map(|(_position, delivery)| {
                            WeatherMessage::RainOutlook(RainOutlookMessage::PrecipitationModel(
                                delivery,
                            ))
                        }),
                ])
            }),
            while_live(self.wind_force.state.liveness(&self.state), || {
                self.system_bus
                    .keyed_snapshot_subscription::<Wind, GeoCoordinates>(
                        open_meteo,
                        |bus, inputs| OnBus { bus, inputs },
                    )
                    .map(|(_position, delivery)| {
                        WeatherMessage::WindForce(WindForceMessage::Wind(delivery))
                    })
            }),
            while_live(pollen_liveness, || {
                self.system_bus
                    .keyed_snapshot_subscription::<Pollen, GeoCoordinates>(
                        open_meteo,
                        |bus, inputs| OnBus { bus, inputs },
                    )
                    .map(|(_position, delivery)| WeatherMessage::Pollen(delivery))
            }),
        ])
    }
}
