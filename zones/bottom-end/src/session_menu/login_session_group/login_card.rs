use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, PanelNode};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::LoginSessionGroup;

impl LoginSessionGroup {}

impl LoginSessionGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LoginSession.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let row_input = self.row_input();
        match row {
            name if *name == self.kernel.name() => {
                Some(self.kernel.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.seat.name() => {
                Some(self.seat.hover_card(config, clock, row_input, &self.state))
            }
            name if *name == self.login.name() => {
                Some(self.login.hover_card(config, clock, row_input, &self.state))
            }
            name if *name == self.account.name() => {
                Some(
                    self.account
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.service_manager.name() => {
                Some(
                    self.service_manager
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.compositor.name() => {
                Some(
                    self.compositor
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.desktop_services.name() => Some(
                self.desktop_services
                    .hover_card(config, clock, row_input, &self.state),
            ),
            _ => Some(self.gestures(config, ()).hover_card(Vec::new())),
        }
    }
}
