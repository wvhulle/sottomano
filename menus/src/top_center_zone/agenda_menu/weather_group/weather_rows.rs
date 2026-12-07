use corredo::popovers::{MenuItem, MenuRowLayout};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::{WeatherGroup, WeatherMessage};
use crate::group_indicators::node_tree::{
    CardedNode, NodePlace, PanelNode, PlacedReading, Presence,
};

impl WeatherGroup {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WeatherMessage>> {
        let place = NodePlace::MenuRow(layout);
        let Some(_) = self.location.get() else {
            return (self.presence_of_weather_location() == Presence::Listed)
                .then(|| {
                    self.weather_location.state.menu_item(
                        self.weather_location
                            .view(
                                config,
                                clock,
                                PlacedReading {
                                    reading: &self.location,
                                    place,
                                },
                            )
                            .map(WeatherMessage::WeatherLocation),
                    )
                })
                .into_iter()
                .collect();
        };
        let pollen_input = PlacedReading {
            reading: &self.pollen,
            place,
        };
        [self.outside_temperature.state.menu_item(
            self.outside_temperature
                .view(config, clock, place)
                .map(WeatherMessage::OutsideTemperature),
        )]
        .into_iter()
        .chain((self.rain_outlook.presence() == Presence::Listed).then(|| {
            self.rain_outlook.state.menu_item(
                self.rain_outlook
                    .view(config, clock, place)
                    .map(WeatherMessage::RainOutlook),
            )
        }))
        .chain([self.wind_force.state.menu_item(
            self.wind_force
                .view(config, clock, place)
                .map(WeatherMessage::WindForce),
        )])
        .chain(
            self.allergen_levels
                .rows_view(config, clock, &self.pollen, layout)
                .into_iter()
                .map(|row| row.map(WeatherMessage::AllergenLevels)),
        )
        .chain(
            (self.presence_of_pollen_source() == Presence::Listed).then(|| {
                self.pollen_source.state.menu_item(
                    self.pollen_source
                        .view(config, clock, pollen_input)
                        .map(WeatherMessage::PollenSource),
                )
            }),
        )
        .collect()
    }
}

impl WeatherGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Weather.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.outside_temperature.name();
        let row = self.state.headline_row(row, &headline_name);
        let pollen_input = PlacedReading {
            reading: &self.pollen,
            place: NodePlace::PanelItem,
        };
        match row {
            name if *name == self.weather_location.name() => {
                Some(self.weather_location.hover_card(
                    config,
                    clock,
                    PlacedReading {
                        reading: &self.location,
                        place: NodePlace::PanelItem,
                    },
                ))
            }
            name if *name == self.outside_temperature.name() => Some(
                self.outside_temperature
                    .hover_card(config, clock, NodePlace::PanelItem),
            ),
            name if *name == self.rain_outlook.name() => Some(self.rain_outlook.hover_card(
                config,
                clock,
                NodePlace::PanelItem,
            )),
            name if *name == self.wind_force.name() => Some(self.wind_force.hover_card(
                config,
                clock,
                NodePlace::PanelItem,
            )),
            name if *name == self.pollen_source.name() => {
                Some(self.pollen_source.hover_card(config, clock, pollen_input))
            }
            name => match self
                .allergen_levels
                .levels
                .iter()
                .find(|allergen_level| allergen_level.name() == *name)
            {
                Some(allergen_level) => {
                    Some(allergen_level.hover_card(config, clock, pollen_input))
                }
                None => None,
            },
        }
    }
}
