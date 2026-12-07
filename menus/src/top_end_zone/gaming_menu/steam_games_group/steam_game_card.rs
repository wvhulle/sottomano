use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{GameActivity, GameRowInput, SteamGame};
use crate::group_indicators::node_tree::{HoverCarded, NodeCard, NodePlace};

impl SteamGame {
    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        activity: GameActivity<'_>,
        row: &NodeName,
        clock: Clock,
    ) -> NodeCard {
        let place = NodePlace::PanelItem;
        let row_input = GameRowInput { activity, place };
        match row {
            name if *name == self.running_game.name() => {
                self.running_game.card(config, clock, row_input)
            }
            name if *name == self.processes.name() => self.processes.card(config, clock, row_input),
            name if *name == self.install_size.name() => {
                self.install_size.card(config, clock, row_input)
            }
            name if *name == self.protondb.name() => self.protondb.card(config, clock, place),
            name if *name == self.launch.name() => self.launch.card(config, clock, place),
            name if *name == self.controller_config.name() => {
                self.controller_config.card(config, clock, place)
            }
            name if *name == self.store_page.name() => self.store_page.card(config, clock, place),
            _ => NodeCard::default(),
        }
    }
}
