use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::ColorTemperatureGroup;

impl ColorTemperatureGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ColorTemperature.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        match row {
            name if *name == self.warmth.name() => {
                Some(
                    self.warmth
                        .hover_card(config, clock, &self.gamma, &self.state),
                )
            }
            name if *name == self.dimming.name() => {
                Some(
                    self.dimming
                        .hover_card(config, clock, &self.gamma, &self.state),
                )
            }
            name if *name == self.sun_follow.name() => {
                Some(self.sun_follow.hover_card(config, clock, (), &self.state))
            }
            _ => None,
        }
    }
}
