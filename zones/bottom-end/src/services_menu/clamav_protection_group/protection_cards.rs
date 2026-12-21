use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::ClamavProtectionGroup;

impl ClamavProtectionGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::ClamavProtection.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let headline_name = self.unresolved_detections.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.unresolved_detections.name() => Some(
                self.unresolved_detections
                    .hover_card(config, clock, &self.detections, &self.state),
            ),
            name if *name == self.protection_state.name() => {
                Some(self.protection_state.hover_card(
                    config,
                    clock,
                    self.protection_readings(),
                    &self.state,
                ))
            }
            name if *name == self.signature_freshness.name() => {
                Some(self.signature_freshness.hover_card(
                    config,
                    clock,
                    self.freshness_readings(),
                    &self.state,
                ))
            }
            name if *name == self.scan_progress.name() => Some(self.scan_progress.hover_card(
                config,
                clock,
                self.scan_readings(),
                &self.state,
            )),
            _ => None,
        }
    }
}
