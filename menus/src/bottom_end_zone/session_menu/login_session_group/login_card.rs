use sottomano_surfaces::indicator_group_identity::NodeName;
use sottomano_toml_config::Config;

use super::LoginSessionGroup;
use crate::group_indicators::node_tree::{NodeCard, NodePlace, PanelNode};

impl LoginSessionGroup {
    #[must_use]
    pub fn card(&self, config: &Config, row: &NodeName) -> NodeCard {
        let readings = &self.readings;
        let place = NodePlace::PanelItem;
        let row_input = self.row_input(place);
        match row {
            name if *name == self.kernel.name() => {
                NodeCard::described(self.kernel.sections(), &self.kernel.gestures(config, place))
            }
            name if *name == self.seat.name() => NodeCard::described(
                self.seat.sections(readings),
                &self.seat.gestures(config, row_input),
            ),
            name if *name == self.login.name() => NodeCard::described(
                self.login.sections(readings),
                &self.login.gestures(config, row_input),
            ),
            name if *name == self.account.name() => NodeCard::described(
                self.account.sections(readings),
                &self.account.gestures(config, row_input),
            ),
            name if *name == self.service_manager.name() => NodeCard::described(
                self.service_manager.sections(readings),
                &self.service_manager.gestures(config, row_input),
            ),
            name if *name == self.compositor.name() => NodeCard::described(
                self.compositor.sections(readings),
                &self.compositor.gestures(config, row_input),
            ),
            name if *name == self.desktop_services.name() => NodeCard::described(
                self.desktop_services.sections(readings),
                &self.desktop_services.gestures(config, row_input),
            ),
            _ => NodeCard::described(Vec::new(), &self.gestures(config, place)),
        }
    }
}
