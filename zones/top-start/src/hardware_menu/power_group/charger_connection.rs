use sottomano_surfaces::{
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::battery_power_profiles::upower_battery_state::{
    Battery, ChargeStatus,
};
use sottomano_toml_config::severity::Severity;
use uom::si::{f64::Ratio, ratio::percent};

const FULL_LEVEL_PERCENT: f64 = 80.0;
const HIGH_LEVEL_PERCENT: f64 = 55.0;
const MEDIUM_LEVEL_PERCENT: f64 = 30.0;
const LOW_LEVEL_PERCENT: f64 = 15.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargerConnection {
    Charging,
    PluggedIdle,
    Unplugged,
    Unreported,
}

impl From<ChargeStatus> for ChargerConnection {
    fn from(status: ChargeStatus) -> Self {
        match status {
            ChargeStatus::Charging => ChargerConnection::Charging,
            ChargeStatus::Full | ChargeStatus::NotCharging => ChargerConnection::PluggedIdle,
            ChargeStatus::Discharging => ChargerConnection::Unplugged,
            ChargeStatus::Unreported => ChargerConnection::Unreported,
        }
    }
}

impl From<&Battery> for ChargerConnection {
    fn from(battery: &Battery) -> Self {
        ChargerConnection::from(battery.status)
    }
}

impl ChargerConnection {
    #[must_use]
    pub fn feeds_from_charger(self) -> bool {
        matches!(
            self,
            ChargerConnection::Charging | ChargerConnection::PluggedIdle
        )
    }

    #[must_use]
    pub fn battery_glyph(self, capacity: Ratio) -> IconGlyph {
        match self {
            ChargerConnection::Charging => Phosphor::BatteryCharging(Weight::Regular).into(),
            ChargerConnection::PluggedIdle => Phosphor::PlugCharging(Weight::Regular).into(),
            ChargerConnection::Unplugged | ChargerConnection::Unreported => {
                battery_level_glyph(capacity)
            }
        }
    }

    #[must_use]
    pub fn status_look(self, unplugged_state: StatusLook) -> StatusLook {
        if self.feeds_from_charger() {
            StatusLook {
                severity: Severity::Good,
                ..StatusLook::default()
            }
        } else {
            unplugged_state
        }
    }
}

fn battery_level_glyph(capacity: Ratio) -> IconGlyph {
    let level_percent = capacity.get::<percent>();
    let level_glyph = if level_percent > FULL_LEVEL_PERCENT {
        Phosphor::BatteryFull(Weight::Regular)
    } else if level_percent > HIGH_LEVEL_PERCENT {
        Phosphor::BatteryHigh(Weight::Regular)
    } else if level_percent > MEDIUM_LEVEL_PERCENT {
        Phosphor::BatteryMedium(Weight::Regular)
    } else if level_percent > LOW_LEVEL_PERCENT {
        Phosphor::BatteryLow(Weight::Regular)
    } else {
        Phosphor::BatteryWarning(Weight::Regular)
    };
    level_glyph.into()
}
