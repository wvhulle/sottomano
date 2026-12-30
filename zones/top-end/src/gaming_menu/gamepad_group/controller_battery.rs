use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::popovers::ControlledValue;
use gamepad_steer_proxy::connected_gamepads::{
    BatteryCharge, CapacityLevel, ConnectedGamepad, GamepadPower, GamepadTransport,
    PhysicalGamepadLink,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, IndicatorNode, Presence, SectionNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{SectionBody, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::controller_indicators::ControllerIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph, status_look::StatusLook, themed_text::panel_figures,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ControllerGroup, ControllerIndicatorMessage, ControllerInput};
pub struct ControllerBattery {
    pub power: GamepadPower,
}

impl ControllerBattery {
    fn charge_severity(&self) -> Severity {
        match self.power {
            GamepadPower::Discharging(BatteryCharge {
                capacity_level: CapacityLevel::Critical | CapacityLevel::Low,
                ..
            }) => Severity::Warning,
            GamepadPower::Discharging(_)
            | GamepadPower::Charging(_)
            | GamepadPower::Full
            | GamepadPower::NoBattery => Severity::Normal,
        }
    }

    fn charge_description(&self) -> String {
        match self.power {
            GamepadPower::NoBattery => "no battery reported".to_owned(),
            GamepadPower::Discharging(charge) => charge.percent.to_string(),
            GamepadPower::Charging(charge) => format!("{}, charging", charge.percent),
            GamepadPower::Full => "full".to_owned(),
        }
    }
}

impl ControllerBattery {
    fn glyph(&self) -> Phosphor {
        match self.power {
            GamepadPower::Charging(_) => Phosphor::BatteryCharging(Weight::Regular),
            GamepadPower::Full => Phosphor::BatteryFull(Weight::Regular),
            GamepadPower::Discharging(charge) => match charge.capacity_level {
                CapacityLevel::Critical | CapacityLevel::Low => {
                    Phosphor::BatteryWarning(Weight::Regular)
                }
                CapacityLevel::Normal => Phosphor::BatteryMedium(Weight::Regular),
                CapacityLevel::Full => Phosphor::BatteryFull(Weight::Regular),
                CapacityLevel::High | CapacityLevel::Unknown | CapacityLevel::Unreported => {
                    Phosphor::BatteryHigh(Weight::Regular)
                }
            },
            GamepadPower::NoBattery => Phosphor::BatteryHigh(Weight::Regular),
        }
    }

    fn status_look() -> StatusLook {
        StatusLook::default()
    }

    fn label(&self) -> Option<String> {
        match self.power {
            GamepadPower::Discharging(charge) | GamepadPower::Charging(charge) => {
                Some(charge.percent.to_string())
            }
            GamepadPower::Full => Some("full".to_owned()),
            GamepadPower::NoBattery => None,
        }
    }
}

impl From<&ControllerBattery> for SectionBody {
    fn from(controller_battery: &ControllerBattery) -> Self {
        SectionBody::from(dictionary_table([LabeledValue::new(
            "Battery",
            controller_battery.charge_description(),
        )
        .level(controller_battery.charge_severity())]))
    }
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

pub struct ControllerBatteryCharge {
    pub state: ChildState,
    pub sections: BTreeMap<ControllerBatterySection, SectionNode<ControllerBatteryCharge>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ControllerBatterySection {
    Charge,
}

impl Default for ControllerBatteryCharge {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                ControllerBatterySection::Charge,
                SectionNode::<ControllerBatteryCharge>::listed(
                    "Charge",
                    |_node, input, _config, _clock| {
                        input
                            .gamepad_state
                            .controllers
                            .titled_section("Charge", |_| {
                                match ControllerBattery::shown_battery(input.gamepad, input.link) {
                                    Some(battery) => SectionBody::from(&battery),
                                    None => SectionBody::from(dictionary_table([])),
                                }
                            })
                    },
                ),
            )]),
        }
    }
}

impl Display for ControllerBatteryCharge {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerIndicatorKey::Battery.fmt(formatter)
    }
}

impl Index<ControllerBatterySection> for ControllerBatteryCharge {
    type Output = SectionNode<ControllerBatteryCharge>;

    fn index(&self, section: ControllerBatterySection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for ControllerBatteryCharge {
    type ChildKey = ControllerBatterySection;
    type Child = SectionNode<ControllerBatteryCharge>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = ControllerBatterySection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ControllerGroup> for ControllerBatteryCharge {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ControllerInput<'_>, _clock: Clock) -> Presence {
        match ControllerBattery::shown_battery(input.gamepad, input.link) {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        ControllerBattery {
            power: GamepadPower::NoBattery,
        }
        .glyph()
        .into()
    }

    fn icon<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        status_glyph(
            ControllerBattery {
                power: input.gamepad.power,
            }
            .glyph()
            .into(),
            ControllerBattery::status_look(),
            config.theme.font.icon_size_px,
        )
    }
    fn value<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ControllerIndicatorMessage> {
        match (ControllerBattery {
            power: input.gamepad.power,
        })
        .label()
        {
            Some(label) => ControlledValue::Uncontrolled(
                panel_figures(&config.theme.font, label)
                    .style(ControllerBattery::status_look().text_style())
                    .into(),
            ),
            None => ControlledValue::Absent,
        }
    }
}
