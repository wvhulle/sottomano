use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{ChildEvent, KeyedChildEvent, Liveness};
use sottomano_surfaces::{
    background_runtime::background_work::source_subscription,
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_keys::weather_indicators::WeatherIndicatorKey,
};
use sottomano_system_readings::weather::{
    buienradar_rain::RainSource,
    open_meteo_pollen::PollenForecastSource,
    open_meteo_precipitation_model::PrecipitationModelSource,
    open_meteo_temperature::OutdoorTemperatureSource,
    open_meteo_wind::WindSource,
    situo_location_fix::{ForecastGrid, LocationUpdateSource},
};

use super::{WeatherGroup, WeatherIndicatorMessage, WeatherMessage};

fn indicator_delivery(
    key: WeatherIndicatorKey,
    message: WeatherIndicatorMessage,
) -> WeatherMessage {
    WeatherMessage::Indicator(KeyedChildEvent {
        key,
        event: ChildEvent::Node(message),
    })
}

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
    pub fn subscription(
        &self,
        location: &LatestSourceValue<LocationUpdateSource>,
    ) -> Subscription<WeatherMessage> {
        let Some(here) = location.get() else {
            return Subscription::none();
        };
        let open_meteo = ForecastGrid::OpenMeteo.snapped(here.fix.position);
        let buienradar = ForecastGrid::Buienradar.snapped(here.fix.position);
        let live = |key| self.indicators.liveness_among([key], &self.state);
        let shows_pollen = |key: &WeatherIndicatorKey| match key {
            WeatherIndicatorKey::Allergen(_) | WeatherIndicatorKey::PollenSource => true,
            WeatherIndicatorKey::WeatherLocation
            | WeatherIndicatorKey::OutsideTemperature
            | WeatherIndicatorKey::RainOutlook
            | WeatherIndicatorKey::WindForce => false,
        };
        let pollen_keys = self
            .indicators
            .entries
            .keys()
            .filter(|key| shows_pollen(key))
            .cloned();
        let pollen_liveness = match self.indicators.liveness_among(pollen_keys, &self.state) {
            Liveness::Closed => self.state.liveness(),
            open => open,
        };
        Subscription::batch([
            while_live(live(WeatherIndicatorKey::OutsideTemperature), || {
                self.system_bus
                    .subscription(|bus| {
                        source_subscription(OutdoorTemperatureSource {
                            system_bus: bus,
                            geo_coordinates: open_meteo,
                        })
                    })
                    .map(|delivery| {
                        indicator_delivery(
                            WeatherIndicatorKey::OutsideTemperature,
                            WeatherIndicatorMessage::Temperature(delivery),
                        )
                    })
            }),
            while_live(live(WeatherIndicatorKey::RainOutlook), || {
                Subscription::batch([
                    self.system_bus
                        .subscription(|bus| {
                            source_subscription(RainSource {
                                system_bus: bus,
                                geo_coordinates: buienradar,
                            })
                        })
                        .map(|delivery| {
                            indicator_delivery(
                                WeatherIndicatorKey::RainOutlook,
                                WeatherIndicatorMessage::Rain(delivery),
                            )
                        }),
                    self.system_bus
                        .subscription(|bus| {
                            source_subscription(PrecipitationModelSource {
                                system_bus: bus,
                                geo_coordinates: open_meteo,
                            })
                        })
                        .map(|delivery| {
                            indicator_delivery(
                                WeatherIndicatorKey::RainOutlook,
                                WeatherIndicatorMessage::PrecipitationModel(delivery),
                            )
                        }),
                ])
            }),
            while_live(live(WeatherIndicatorKey::WindForce), || {
                self.system_bus
                    .subscription(|bus| {
                        source_subscription(WindSource {
                            system_bus: bus,
                            geo_coordinates: open_meteo,
                        })
                    })
                    .map(|delivery| {
                        indicator_delivery(
                            WeatherIndicatorKey::WindForce,
                            WeatherIndicatorMessage::Wind(delivery),
                        )
                    })
            }),
            while_live(pollen_liveness, || {
                self.system_bus
                    .subscription(|bus| {
                        source_subscription(PollenForecastSource {
                            system_bus: bus,
                            geo_coordinates: open_meteo,
                        })
                    })
                    .map(WeatherMessage::Pollen)
            }),
        ])
    }
}
