use sottomano_panel_nodes::group_indicators::{
    node_tree::{KeyedChildEvent, NodeStateMessage},
    slider_control::ControlMessage,
};
use sottomano_surfaces::indicator_keys::power_indicators::PowerIndicatorKey;
use sottomano_system_readings::{
    Source,
    battery_power_profiles::{
        battery_time_forecast::ChargeCurve,
        cpu_tuning_platform_profile::{CpuTuning, CpuTuningSource},
        power_profiles_daemon::Profile,
        upower_battery_state::{Battery, BatterySource, ChargerSupply, ChargerSupplySource},
    },
};

use super::power_profile::power_profile_control::ProfileControlMessage;

#[derive(Debug, Clone)]
pub enum PowerMessage {
    Battery(Result<Battery, <BatterySource as Source>::SourceError>),
    ChargeCurveLoaded(Box<ChargeCurve>),
    ProfileControl(ProfileControlMessage),
    Indicator(KeyedChildEvent<PowerIndicatorKey, PowerIndicatorMessage>),
    State(NodeStateMessage),
}

#[derive(Debug, Clone)]
pub enum PowerIndicatorMessage {
    ProfileSlider(ControlMessage),
    SwitchToProfile(Profile),
    CpuTuning(Result<CpuTuning, <CpuTuningSource as Source>::SourceError>),
    Charger(Result<ChargerSupply, <ChargerSupplySource as Source>::SourceError>),
}

impl From<KeyedChildEvent<PowerIndicatorKey, PowerIndicatorMessage>> for PowerMessage {
    fn from(event: KeyedChildEvent<PowerIndicatorKey, PowerIndicatorMessage>) -> Self {
        PowerMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for PowerMessage {
    fn from(message: NodeStateMessage) -> Self {
        PowerMessage::State(message)
    }
}
