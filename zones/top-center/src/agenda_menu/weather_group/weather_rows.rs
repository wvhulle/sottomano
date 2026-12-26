use corredo::popovers::{MenuItem, MenuRowLayout};
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{
        hover_card_body::shown_hover_card::HoverCard, latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, NodeName},
};
use sottomano_system_readings::weather::situo_location_fix::LocationUpdateSource;
use sottomano_toml_config::Config;

use super::{WeatherGroup, WeatherMessage};

impl WeatherGroup {
    pub fn rows_view<'node>(
        &'node self,
        location: &'node LatestSourceValue<LocationUpdateSource>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, WeatherMessage>> {
        let place = DrawPlacement::IndicatorRow(layout);
        let Some(_) = location.get() else {
            return (self.presence_of_weather_location(location) == Presence::Listed)
                .then(|| {
                    self.weather_location.state.menu_item(
                        self.weather_location
                            .view(config, clock, place, location, &self.state)
                            .map(WeatherMessage::WeatherLocation),
                        &self.state,
                    )
                })
                .into_iter()
                .collect();
        };
        let pollen_input = &self.pollen;
        [self.outside_temperature.state.menu_item(
            self.outside_temperature
                .view(config, clock, place, (), &self.state)
                .map(WeatherMessage::OutsideTemperature),
            &self.state,
        )]
        .into_iter()
        .chain((self.rain_outlook.presence() == Presence::Listed).then(|| {
            self.rain_outlook.state.indicator.menu_item(
                self.rain_outlook
                    .view(config, clock, place, (), &self.state)
                    .map(WeatherMessage::RainOutlook),
                &self.state,
            )
        }))
        .chain([self.wind_force.state.menu_item(
            self.wind_force
                .view(config, clock, place, (), &self.state)
                .map(WeatherMessage::WindForce),
            &self.state,
        )])
        .chain(
            self.allergen_levels
                .rows_view(config, clock, &self.pollen, layout, &self.state)
                .into_iter()
                .map(|row| row.map(WeatherMessage::AllergenLevels)),
        )
        .chain(
            (self.presence_of_pollen_source() == Presence::Listed).then(|| {
                self.pollen_source.state.menu_item(
                    self.pollen_source
                        .view(config, clock, place, pollen_input, &self.state)
                        .map(WeatherMessage::PollenSource),
                    &self.state,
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
    pub fn card(
        &self,
        location: &LatestSourceValue<LocationUpdateSource>,
        config: &Config,
        clock: Clock,
        row: &NodeName,
    ) -> Option<HoverCard> {
        let headline_name = self.outside_temperature.name();
        let row = self.state.headline_row(row, &headline_name);
        let pollen_input = &self.pollen;
        match row {
            name if *name == self.weather_location.name() => Some(
                self.weather_location
                    .hover_card(config, clock, location, &self.state),
            ),
            name if *name == self.outside_temperature.name() => Some(
                self.outside_temperature
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == self.rain_outlook.name() => {
                Some(self.rain_outlook.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.wind_force.name() => {
                Some(self.wind_force.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.pollen_source.name() => {
                Some(
                    self.pollen_source
                        .hover_card(config, clock, pollen_input, &self.state),
                )
            }
            name => self
                .allergen_levels
                .levels
                .iter()
                .find(|allergen_level| allergen_level.name() == *name)
                .map(|allergen_level| {
                    allergen_level.hover_card(config, clock, pollen_input, &self.state)
                }),
        }
    }
}
