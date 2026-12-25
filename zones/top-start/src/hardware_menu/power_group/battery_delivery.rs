use sottomano_panel_nodes::group_indicators::node_tree::{CardedNode, NodeAction};
use sottomano_surfaces::background_runtime::clock::Clock;
use sottomano_system_readings::{
    Source,
    battery_power_profiles::upower_battery_state::{Battery, BatterySource},
};
use sottomano_toml_config::Config;

use super::{
    PowerGroup, PowerMessage,
    battery_charge::BatteryCharge,
    battery_time::battery_time_left::battery_time,
    charger_connection::ChargerConnection,
    charger_notices::charger_notices,
    power_flow::{PowerFlow, power_draw},
    power_profile::PowerProfileMessage,
};
use crate::hardware_menu::power_group::BatteryTimeLeft;

impl PowerGroup {
    pub(super) fn receive_battery(
        &mut self,
        delivery: Result<Battery, <BatterySource as Source>::SourceError>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PowerMessage> {
        let previous_connection = self.battery.get().map(ChargerConnection::from);
        self.battery.receive(delivery, clock);
        let Some(battery) = self.battery.get() else {
            return NodeAction::None;
        };
        let learned = self
            .charge_curve
            .learn(battery, clock.instant)
            .map(PowerMessage::ChargeCurveLoaded);
        let observed = self
            .power_profile
            .profile
            .observe_battery(battery, clock.instant)
            .map(|control_message| {
                PowerMessage::PowerProfile(PowerProfileMessage::Control(control_message))
            });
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
                &BatteryCharge::charge_alert(battery, config.panel_menus.hardware.power.charge),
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
                    &PowerFlow::flow_alert(&draw, config.panel_menus.hardware.power.battery_draw),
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
                    &BatteryTimeLeft::time_alert(time, profile, config),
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
                observed.into(),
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
