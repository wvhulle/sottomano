use sottomano_surfaces::{
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    ConnectedGamepad, GamepadPower, GamepadTransport, PhysicalGamepadLink,
};
use sottomano_toml_config::severity::Severity;

use crate::group_indicators::{
    group_indicator::GroupIndicator,
    indicator_alert::IndicatorAlert,
    indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
};

const LOW_BATTERY_PERCENT: u8 = 15;

pub struct ControllerBatteryIndicator {
    pub power: GamepadPower,
}

impl ControllerBatteryIndicator {
    pub(super) fn battery_level(&self) -> BatteryLevel {
        if matches!(self.power, GamepadPower::Discharging(percent) if percent <= LOW_BATTERY_PERCENT)
        {
            BatteryLevel::Low
        } else {
            BatteryLevel::Comfortable
        }
    }

    fn charge_description(&self) -> String {
        match self.power {
            GamepadPower::NoBattery => "no battery reported".to_owned(),
            GamepadPower::Discharging(percent) => format!("{percent}%"),
            GamepadPower::Charging(percent) => format!("{percent}%, charging"),
            GamepadPower::Full => "full".to_owned(),
        }
    }
}

impl ControllerBatteryIndicator {
    #[must_use]
    pub fn alert(&self) -> IndicatorAlert {
        let severity = match self.battery_level() {
            BatteryLevel::Low => Severity::Warning,
            BatteryLevel::Comfortable => Severity::Normal,
        };
        IndicatorAlert::of_severity(CONTROLLER_BATTERY_NAME, severity)
    }

    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        let glyph = match self.power {
            GamepadPower::Charging(_) => Phosphor::BatteryCharging(Weight::Regular),
            GamepadPower::Full => Phosphor::BatteryFull(Weight::Regular),
            GamepadPower::Discharging(percent) if percent <= LOW_BATTERY_PERCENT => {
                Phosphor::BatteryWarning(Weight::Regular)
            }
            GamepadPower::Discharging(percent) if percent <= 50 => {
                Phosphor::BatteryMedium(Weight::Regular)
            }
            GamepadPower::Discharging(_) | GamepadPower::NoBattery => {
                Phosphor::BatteryHigh(Weight::Regular)
            }
        };
        let label = match self.power {
            GamepadPower::Discharging(percent) | GamepadPower::Charging(percent) => {
                ReadoutLabel::Labeled(format!("{percent}%"))
            }
            GamepadPower::Full => ReadoutLabel::Labeled("full".to_owned()),
            GamepadPower::NoBattery => ReadoutLabel::Unlabeled,
        };
        GroupIndicator::glyph_only(CONTROLLER_BATTERY_NAME, glyph.into())
            .with_alert(self.alert())
            .with_readout(IndicatorReadout {
                label,
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        vec![Section::new(
            "Charge",
            dictionary_table([
                LabeledValue::new("Battery", self.charge_description()).level(
                    if self.battery_level() == BatteryLevel::Low {
                        Severity::Warning
                    } else {
                        Severity::Normal
                    },
                ),
            ]),
        )]
    }
}

const CONTROLLER_BATTERY_NAME: &str = "Controller battery";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryLevel {
    Low,
    Comfortable,
}

impl ControllerBatteryIndicator {
    pub(super) fn shown_battery(
        gamepad: &ConnectedGamepad,
        link: &PhysicalGamepadLink,
    ) -> Option<ControllerBatteryIndicator> {
        if matches!(link.transport, GamepadTransport::Bluetooth { .. })
            || gamepad.power == GamepadPower::NoBattery
        {
            return None;
        }
        Some(ControllerBatteryIndicator {
            power: gamepad.power,
        })
    }

    pub(super) fn battery_rows<'view>(
        gamepad: &ConnectedGamepad,
        link: &PhysicalGamepadLink,
    ) -> Vec<GroupIndicator<'view>> {
        Self::shown_battery(gamepad, link)
            .map(ControllerBatteryIndicator::indicator)
            .into_iter()
            .collect()
    }
}
