use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::ColorTemperatureGroup;
use crate::group_indicators::node_tree::{CardedNode, NodePlace, PlacedReading};

impl ColorTemperatureGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ColorTemperature.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.warmth.name() => Some(self.warmth.hover_card(
                config,
                clock,
                PlacedReading {
                    reading: &self.gamma,
                    place: NodePlace::PanelItem,
                },
            )),
            name if *name == self.dimming.name() => Some(self.dimming.hover_card(
                config,
                clock,
                PlacedReading {
                    reading: &self.gamma,
                    place: NodePlace::PanelItem,
                },
            )),
            name if *name == self.sun_follow.name() => Some(self.sun_follow.hover_card(
                config,
                clock,
                NodePlace::PanelItem,
            )),
            _ => None,
        }
    }
}
