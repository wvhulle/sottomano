use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::{GameActivity, GameRowFromParent, SteamGame};

impl SteamGame {
    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        activity: GameActivity<'_>,
        row: &NodeName,
        clock: Clock,
    ) -> Option<HoverCard> {
        let row_input = GameRowFromParent { activity };
        match row {
            name if *name == self.running_game.name() => {
                Some(
                    self.running_game
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.processes.name() => {
                Some(
                    self.processes
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.install_size.name() => {
                Some(
                    self.install_size
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.protondb.name() => {
                Some(self.protondb.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.launch.name() => {
                Some(self.launch.hover_card(config, clock, (), &self.state))
            }
            name if *name == self.controller_config.name() => Some(
                self.controller_config
                    .hover_card(config, clock, (), &self.state),
            ),
            name if *name == self.store_page.name() => {
                Some(self.store_page.hover_card(config, clock, (), &self.state))
            }
            _ => None,
        }
    }
}
