use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::gpu_card::GpuCard;

impl GpuCard {
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> Option<HoverCard> {
        let headline_name = self.gpu_load.name();
        let row = self.state.headline_row(row, &headline_name);
        match row {
            name if *name == self.gpu_load.name() => {
                Some(
                    self.gpu_load
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.gpu_core_clock.name() => {
                Some(
                    self.gpu_core_clock
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.gpu_memory_use.name() => {
                Some(
                    self.gpu_memory_use
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.gpu_temperature.name() => {
                Some(
                    self.gpu_temperature
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            name if *name == self.gpu_power.name() => {
                Some(
                    self.gpu_power
                        .hover_card(config, clock, self.row_input(), &self.state),
                )
            }
            _ => None,
        }
    }
}
