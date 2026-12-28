use sottomano_panel_nodes::group_indicators::node_tree::NodeAction;
use sottomano_surfaces::{
    background_runtime::clock::Clock, indicator_keys::power_indicators::PowerIndicatorKey,
    menu_handles::menu_group_keys::HardwareGroupKey,
};
use sottomano_system_readings::{
    Source,
    battery_power_profiles::upower_battery_state::{Battery, BatterySource},
};
use sottomano_toml_config::Config;

use super::{
    PowerGroup, PowerMessage, charger_connection::ChargerConnection,
    charger_notices::charger_notices,
};

impl PowerGroup {
    pub(super) fn receive_battery(
        &mut self,
        group_key: &HardwareGroupKey,
        delivery: Result<Battery, <BatterySource as Source>::SourceError>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PowerMessage> {
        let previous_connection = self.readings.battery.get().map(ChargerConnection::from);
        self.readings.battery.receive(delivery, clock);
        let Some(battery) = self.readings.battery.get() else {
            return NodeAction::None;
        };
        let learned = self
            .readings
            .charge_curve
            .learn(battery, clock.instant)
            .map(PowerMessage::ChargeCurveLoaded);
        let observed = self
            .readings
            .profile
            .observe_battery(battery, clock.instant)
            .map(PowerMessage::ProfileControl);
        let notices = match previous_connection {
            Some(previous) => charger_notices(
                previous,
                ChargerConnection::from(battery),
                &config.panel_menus.hardware.power.sounds,
            ),
            None => Vec::new(),
        };
        let raised_alerts = [
            PowerIndicatorKey::BatteryCharge,
            PowerIndicatorKey::PowerFlow,
            PowerIndicatorKey::BatteryTimeLeft,
        ]
        .map(|key| self.reading_changed(group_key, key, config, clock));
        [learned.into(), observed.into()]
            .into_iter()
            .chain(raised_alerts)
            .chain(notices.into_iter().map(NodeAction::Notify))
            .collect()
    }
}
