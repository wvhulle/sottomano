use gamepad_steer_proxy::controller_family::ControllerFamily;
use sottomano_panel_nodes::group_indicators::node_tree::CardedNode;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::NodeName,
};
use sottomano_toml_config::Config;

use super::{ControllerRowFromParent, controller_group::ControllerGroup};

impl<Family: ControllerFamily> ControllerGroup<Family> {
    #[must_use]
    pub fn card(
        &self,
        config: &Config,
        clock: Clock,
        input: ControllerRowFromParent<'_>,
        row: &NodeName,
    ) -> Option<HoverCard> {
        let headline_name = self.connected.name();
        let row = self.state.headline_row(row, &headline_name);
        let row_input = input;
        match row {
            name if *name == self.connected.name() => {
                Some(
                    self.connected
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.compositor_driving.name() => Some(
                self.compositor_driving
                    .hover_card(config, clock, row_input, &self.state),
            ),
            name if *name == self.link.name() => {
                Some(self.link.hover_card(config, clock, row_input, &self.state))
            }
            name if *name == self.radio.name() => {
                Some(self.radio.hover_card(config, clock, row_input, &self.state))
            }
            name if *name == self.battery.name() => {
                Some(
                    self.battery
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.firmware.name() => {
                Some(
                    self.firmware
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            name if *name == self.usb_cable.name() => {
                Some(
                    self.usb_cable
                        .hover_card(config, clock, row_input, &self.state),
                )
            }
            _ => None,
        }
    }
}
