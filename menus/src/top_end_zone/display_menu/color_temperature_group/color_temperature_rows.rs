use corredo::popovers::{MenuItem, MenuRowLayout};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_toml_config::Config;

use super::{ColorTemperatureGroup, ColorTemperatureMessage};
use crate::group_indicators::node_tree::{NodePlace, PanelNode, PlacedReading, Presence};

impl ColorTemperatureGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ColorTemperatureMessage>> {
        let place = NodePlace::MenuRow(layout);
        [
            (self.warmth.presence(&self.gamma) == Presence::Listed).then(|| {
                self.warmth.state.menu_item(
                    self.warmth
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.gamma,
                                place,
                            },
                        )
                        .map(ColorTemperatureMessage::Warmth),
                )
            }),
            (self.dimming.presence(&self.gamma) == Presence::Listed).then(|| {
                self.dimming.state.menu_item(
                    self.dimming
                        .view(
                            config,
                            clock,
                            PlacedReading {
                                reading: &self.gamma,
                                place,
                            },
                        )
                        .map(ColorTemperatureMessage::Dimming),
                )
            }),
            (self.sun_follow.presence() == Presence::Listed).then(|| {
                self.sun_follow.state.menu_item(
                    self.sun_follow
                        .view(config, clock, place)
                        .map(ColorTemperatureMessage::SunFollow),
                )
            }),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}
