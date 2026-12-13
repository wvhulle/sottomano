use std::sync::Arc;

use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, NodeAction, PanelNode};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{Source, battery_power_profiles::upower_battery_state::Battery};
use sottomano_toml_config::Config;

use super::{
    PowerGroup, PowerMessage, battery_time::battery_time_left::battery_time,
    charger_connection::ChargerConnection, charger_notices::charger_notices,
    power_flow::power_draw, power_profile::PowerProfileMessage,
};

impl PowerGroup {
    pub(super) fn receive_battery(
        &mut self,
        delivery: Result<Arc<Battery>, <Battery as Source>::SourceError>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PowerMessage> {
        let previous_connection = self.battery.get().map(ChargerConnection::from);
        self.battery.receive_push_polled(delivery, clock);
        let Some(battery) = self.battery.get() else {
            return NodeAction::None;
        };
        let learned = self
            .charge_curve
            .learn(battery, clock.instant)
            .map(PowerMessage::ChargeCurveLoaded);
        let observed = self
            .power_profile
            .update(
                PowerProfileMessage::BatteryObserved(Box::new(self.battery.clone())),
                config,
                clock,
                &self.state,
            )
            .map(PowerMessage::PowerProfile);
        let notices = match previous_connection {
            Some(previous) => charger_notices(
                previous,
                ChargerConnection::from(battery),
                &config.panel_menus.hardware.power.sounds,
            ),
            None => Vec::new(),
        };
        let charge_alert = self
            .battery_charge
            .state
            .raised(
                self.battery_charge.charge_alert(battery),
                &self.battery_charge.name(),
                config,
                clock,
                &self.state,
            )
            .map(PowerMessage::BatteryCharge);
        let profile = &self.power_profile.profile;
        let flow_alert = match power_draw(&self.battery, profile) {
            Some(draw) => self
                .power_flow
                .state
                .raised(
                    self.power_flow.flow_alert(&draw),
                    &self.power_flow.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(PowerMessage::PowerFlow),
            None => NodeAction::None,
        };
        let time_alert = match battery_time(&self.battery, &self.charge_curve, profile) {
            Some(time) => self
                .battery_time_left
                .state
                .raised(
                    self.battery_time_left.time_alert(time, profile, config),
                    &self.battery_time_left.name(),
                    config,
                    clock,
                    &self.state,
                )
                .map(PowerMessage::BatteryTimeLeft),
            None => NodeAction::None,
        };
        NodeAction::Batch(
            [
                learned.into(),
                observed,
                charge_alert,
                flow_alert,
                time_alert,
            ]
            .into_iter()
            .chain(notices.into_iter().map(NodeAction::Notify))
            .collect(),
        )
    }
}
