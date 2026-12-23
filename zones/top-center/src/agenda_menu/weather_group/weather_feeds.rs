use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::Liveness;
use sottomano_surfaces::{
    background_runtime::background_work::polled_subscription,
    hover_cards::latest_source_value::LatestSourceValue,
};
use sottomano_system_readings::weather::{
    buienradar_rain::RainSource,
    open_meteo_pollen::PollenForecastSource,
    open_meteo_precipitation_model::PrecipitationModelSource,
    open_meteo_temperature::OutdoorTemperatureSource,
    open_meteo_wind::WindSource,
    situo_location_fix::{ForecastGrid, LocationUpdateSource},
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
    pub(super) fn feeds(
        &self,
        location: &LatestSourceValue<LocationUpdateSource>,
    ) -> Subscription<WeatherMessage> {
        let Some(here) = location.get() else {
            return Subscription::none();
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
            while_live(self.outside_temperature.state.liveness(&self.state), || {
                self.system_bus
                    .subscription(|bus| {
                        polled_subscription(OutdoorTemperatureSource {
                            system_bus: bus,
                            geo_coordinates: open_meteo,
                        })
                    })
                    .map(|delivery| {
                        WeatherMessage::OutsideTemperature(OutsideTemperatureMessage::Temperature(
                            delivery,
                        ))
                    })
            }),
            while_live(self.rain_outlook.state.liveness(&self.state), || {
                Subscription::batch([
                    self.system_bus
                        .subscription(|bus| {
                            polled_subscription(RainSource {
                                system_bus: bus,
                                geo_coordinates: buienradar,
                            })
                        })
                        .map(|delivery| {
                            WeatherMessage::RainOutlook(RainOutlookMessage::Rain(delivery))
                        }),
                    self.system_bus
                        .subscription(|bus| {
                            polled_subscription(PrecipitationModelSource {
                                system_bus: bus,
                                geo_coordinates: open_meteo,
                            })
                        })
                        .map(|delivery| {
                            WeatherMessage::RainOutlook(RainOutlookMessage::PrecipitationModel(
                                delivery,
                            ))
                        }),
                ])
            }),
            while_live(self.wind_force.state.liveness(&self.state), || {
                self.system_bus
                    .subscription(|bus| {
                        polled_subscription(WindSource {
                            system_bus: bus,
                            geo_coordinates: open_meteo,
                        })
                    })
                    .map(|delivery| WeatherMessage::WindForce(WindForceMessage::Wind(delivery)))
            }),
            while_live(pollen_liveness, || {
                self.system_bus
                    .subscription(|bus| {
                        polled_subscription(PollenForecastSource {
                            system_bus: bus,
                            geo_coordinates: open_meteo,
                        })
                    })
                    .map(WeatherMessage::Pollen)
            }),
        ])
    }
}
