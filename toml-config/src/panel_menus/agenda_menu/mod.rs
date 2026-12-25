pub mod caldav_account;
pub mod focus_session;
pub mod rain_alerts;

use serde::{Deserialize, Serialize};

use self::{
    caldav_account::CaldavAccountConfig, focus_session::FocusSessionConfig,
    rain_alerts::RainAlertsConfig,
};
use crate::panel_pin_setting::PanelPinSetting;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgendaMenuConfig {
    pub clock: ClockGroupConfig,
    pub caldav: CaldavAccountConfig,
    pub weather: WeatherGroupConfig,
    pub focus_session: FocusSessionConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct WeatherGroupConfig {
    pub rain_alerts: RainAlertsConfig,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClockGroupConfig {
    pub local_time: LocalTimeConfig,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct LocalTimeConfig {
    pub pin: PanelPinSetting,
}

impl Default for LocalTimeConfig {
    fn default() -> Self {
        Self {
            pin: PanelPinSetting::Forced,
        }
    }
}
