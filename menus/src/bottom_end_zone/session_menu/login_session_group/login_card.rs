use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::LoginSessionGroup;
use crate::group_indicators::node_tree::{HoverCarded, NodeCard, NodePlace, PanelNode};

impl LoginSessionGroup {}

impl HoverCarded for LoginSessionGroup {
    type CardInput<'input> = &'input NodeName;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::LoginSession.title())
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        row: &'node NodeName,
    ) -> NodeCard {
        let _readings = &self.readings;
        let place = NodePlace::PanelItem;
        let row_input = self.row_input(place);
        match row {
            name if *name == self.kernel.name() => self.kernel.card(config, clock, place),
            name if *name == self.seat.name() => self.seat.card(config, clock, row_input),
            name if *name == self.login.name() => self.login.card(config, clock, row_input),
            name if *name == self.account.name() => self.account.card(config, clock, row_input),
            name if *name == self.service_manager.name() => {
                self.service_manager.card(config, clock, row_input)
            }
            name if *name == self.compositor.name() => {
                self.compositor.card(config, clock, row_input)
            }
            name if *name == self.desktop_services.name() => {
                self.desktop_services.card(config, clock, row_input)
            }
            _ => NodeCard::described(Vec::new(), &self.gestures(config, place)),
        }
    }
}
