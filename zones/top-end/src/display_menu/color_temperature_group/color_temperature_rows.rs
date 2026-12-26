use corredo::popovers::{MenuItem, MenuRowLayout};
use sottomano_panel_nodes::group_indicators::node_tree::{DrawPlacement, PanelNode, Presence};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{ColorTemperatureGroup, ColorTemperatureMessage};
use crate::display_menu::color_temperature_group::GammaSlider;

impl ColorTemperatureGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ColorTemperatureMessage>> {
        let place = DrawPlacement::IndicatorRow(layout);
        [
            (GammaSlider::presence(&self.gamma) == Presence::Listed).then(|| {
                self.warmth.state.menu_item(
                    self.warmth
                        .view(config, clock, place, &self.gamma, &self.state)
                        .map(ColorTemperatureMessage::Warmth),
                    &self.state,
                )
            }),
            (GammaSlider::presence(&self.gamma) == Presence::Listed).then(|| {
                self.dimming.state.menu_item(
                    self.dimming
                        .view(config, clock, place, &self.gamma, &self.state)
                        .map(ColorTemperatureMessage::Dimming),
                    &self.state,
                )
            }),
            (self.sun_follow.presence() == Presence::Listed).then(|| {
                self.sun_follow.state.menu_item(
                    self.sun_follow
                        .view(config, clock, place, (), &self.state)
                        .map(ColorTemperatureMessage::SunFollow),
                    &self.state,
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}
