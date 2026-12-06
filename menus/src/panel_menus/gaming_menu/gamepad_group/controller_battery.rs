use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
};
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    ConnectedGamepad, GamepadPower, GamepadTransport, PhysicalGamepadLink,
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode},
    },
    panel_menus::gaming_menu::gamepad_group::{GamepadInteraction, GamepadMessage},
};

const LOW_BATTERY_PERCENT: u8 = 15;

pub struct ControllerBattery {
    pub power: GamepadPower,
}

impl ControllerBattery {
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

impl ControllerBattery {
    #[must_use]
    pub fn alert(&self) -> IndicatorAlert {
        let severity = match self.battery_level() {
            BatteryLevel::Low => Severity::Warning,
            BatteryLevel::Comfortable => Severity::Normal,
        };
        IndicatorAlert::of_severity(CONTROLLER_BATTERY_NAME, severity)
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

impl ControllerBattery {
    pub(super) fn shown_battery(
        gamepad: &ConnectedGamepad,
        link: &PhysicalGamepadLink,
    ) -> Option<ControllerBattery> {
        if matches!(link.transport, GamepadTransport::Bluetooth { .. })
            || gamepad.power == GamepadPower::NoBattery
        {
            return None;
        }
        Some(ControllerBattery {
            power: gamepad.power,
        })
    }
}

impl<'model> PanelNode<'model> for ControllerBattery {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed(CONTROLLER_BATTERY_NAME)
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(
            match self.power {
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
            }
            .into(),
        )
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for ControllerBattery {
    type Reading = ();

    fn reading(&self) -> Held<'model, ()> {
        Held::Current(&())
    }

    fn readout(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorReadout {
        IndicatorReadout {
            label: match self.power {
                GamepadPower::Discharging(percent) | GamepadPower::Charging(percent) => {
                    ReadoutLabel::Labeled(format!("{percent}%"))
                }
                GamepadPower::Full => ReadoutLabel::Labeled("full".to_owned()),
                GamepadPower::NoBattery => ReadoutLabel::Unlabeled,
            },
            ..IndicatorReadout::default()
        }
    }

    fn alert(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        _clock: Clock,
    ) -> IndicatorAlert {
        ControllerBattery::alert(self)
    }
}
