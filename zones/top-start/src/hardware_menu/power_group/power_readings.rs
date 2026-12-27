use sottomano_panel_nodes::group_indicators::node_tree::{BusLink, GroupState};
use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::{
    battery_power_profiles::upower_battery_state::BatterySource,
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};

use super::{
    battery_time::BatteryTimeIndicator, power_profile::power_profile_control::PowerProfileControl,
};

pub struct PowerReadings {
    pub system_bus: BusLink<SystemBus>,
    pub battery: LatestSourceValue<BatterySource>,
    pub charge_curve: BatteryTimeIndicator,
    pub profile: PowerProfileControl,
}

impl Default for PowerReadings {
    fn default() -> Self {
        Self {
            system_bus: BusLink::Connecting,
            battery: LatestSourceValue::default(),
            charge_curve: BatteryTimeIndicator::default(),
            profile: PowerProfileControl::default(),
        }
    }
}

#[derive(Clone, Copy)]
pub struct PowerInput<'group> {
    pub readings: &'group PowerReadings,
    pub group_state: &'group GroupState,
}
