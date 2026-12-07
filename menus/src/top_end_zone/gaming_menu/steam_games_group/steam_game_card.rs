use sottomano_surfaces::indicator_group_identity::NodeName;
use sottomano_toml_config::Config;

use super::{GameActivity, GameRowInput, SteamGame};
use crate::group_indicators::node_tree::{NodeCard, NodePlace, PanelNode};

impl SteamGame {
    #[must_use]
    pub fn card(&self, config: &Config, activity: GameActivity<'_>, row: &NodeName) -> NodeCard {
        let place = NodePlace::PanelItem;
        let row_input = GameRowInput { activity, place };
        match row {
            name if *name == self.running_game.name() => NodeCard::described(
                self.running_game.sections(activity),
                &self.running_game.gestures(config, row_input),
            ),
            name if *name == self.processes.name() => NodeCard::described(
                self.processes.sections(activity),
                &self.processes.gestures(config, row_input),
            ),
            name if *name == self.install_size.name() => NodeCard::described(
                self.install_size.sections(activity, config),
                &self.install_size.gestures(config, row_input),
            ),
            name if *name == self.protondb.name() => NodeCard::described(
                self.protondb.sections(),
                &self.protondb.gestures(config, place),
            ),
            name if *name == self.launch.name() => {
                NodeCard::described(self.launch.sections(), &self.launch.gestures(config, place))
            }
            name if *name == self.controller_config.name() => NodeCard::described(
                self.controller_config.sections(),
                &self.controller_config.gestures(config, place),
            ),
            name if *name == self.store_page.name() => NodeCard::described(
                self.store_page.sections(),
                &self.store_page.gestures(config, place),
            ),
            _ => NodeCard::default(),
        }
    }
}
