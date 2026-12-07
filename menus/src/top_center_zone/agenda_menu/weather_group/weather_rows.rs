use corredo::popovers::{MenuItem, MenuRowLayout};
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{
    WeatherGroup, WeatherMessage, pollen::PollenRowInput, weather_location::WeatherLocationInput,
};
use crate::group_indicators::node_tree::{NodeCard, NodePlace, PanelNode, Presence};

impl WeatherGroup {
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WeatherMessage>> {
        let place = NodePlace::MenuRow(layout);
        let Some(_) = self.location.get() else {
            return (self.weather_location.presence(&self.location) == Presence::Listed)
                .then(|| {
                    self.weather_location.state.menu_item(
                        self.weather_location
                            .view(
                                config,
                                clock,
                                WeatherLocationInput {
                                    location: &self.location,
                                    place,
                                },
                            )
                            .map(WeatherMessage::WeatherLocation),
                    )
                })
                .into_iter()
                .collect();
        };
        let pollen_input = PollenRowInput {
            pollen: &self.pollen,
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
            (self.pollen_source.presence(&self.pollen) == Presence::Listed).then(|| {
                self.pollen_source.state.menu_item(
                    self.pollen_source
                        .view(config, clock, pollen_input)
                        .map(WeatherMessage::PollenSource),
                )
            }),
        )
        .collect()
    }

    #[must_use]
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> NodeCard {
        let headline_name = self.outside_temperature.name();
        let row = self.state.headline_row(row, &headline_name);
        let pollen_input = PollenRowInput {
            pollen: &self.pollen,
            place: NodePlace::PanelItem,
        };
        match row {
            name if *name == self.weather_location.name() => NodeCard::described(
                self.weather_location.sections(&self.location),
                &self.weather_location.gestures(
                    config,
                    WeatherLocationInput {
                        location: &self.location,
                        place: NodePlace::PanelItem,
                    },
                ),
            ),
            name if *name == self.outside_temperature.name() => NodeCard::described(
                self.outside_temperature.sections(),
                &self
                    .outside_temperature
                    .gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.rain_outlook.name() => NodeCard::described(
                self.rain_outlook.sections(config, clock),
                &self.rain_outlook.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.wind_force.name() => NodeCard::described(
                self.wind_force.sections(),
                &self.wind_force.gestures(config, NodePlace::PanelItem),
            ),
            name if *name == self.pollen_source.name() => NodeCard::described(
                self.pollen_source.sections(&self.pollen),
                &self.pollen_source.gestures(config, pollen_input),
            ),
            name => match self
                .allergen_levels
                .levels
                .iter()
                .find(|allergen_level| allergen_level.name() == *name)
            {
                Some(allergen_level) => NodeCard::described(
                    allergen_level.sections(&self.pollen),
                    &allergen_level.gestures(config, pollen_input),
                ),
                None => NodeCard::default(),
            },
        }
    }
}
