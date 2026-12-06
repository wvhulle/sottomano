use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{Section, dictionary_table, hover_card_source_delivery::HoverCard},
        value_cells::LabeledValue,
    },
};
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    ConnectedGamepad, GamepadPower, GamepadTransport, PhysicalGamepadLink,
};
use sottomano_toml_config::severity::Severity;

use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_alert::IndicatorAlert,
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        gaming_menu::gamepad_group::ControllerGroupNode, menu_routing::PanelMenusMessage,
    },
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

pub struct ControllerBatteryRow<'model> {
    pub group: ControllerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for ControllerBatteryRow<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Row(self.indicator.indicator_key(&self.group.identity()))
    }

    fn liveness(&self) -> Liveness {
        self.indicator
            .node_liveness(&self.group.identity(), self.group.node_states)
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        self.indicator.node_source(self.group.config)
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.indicator
            .node_alerts(&self.group.identity(), self.group.config, clock)
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        self.indicator
            .section_nodes(&self.key(), Liveness::Closed, self.group.config, clock)
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.indicator.node_hover_card(
            &self.group.identity(),
            &self.group.title(),
            self.group.node_states,
            &self.children(clock),
            clock,
        )
    }

    fn refresh(&self, _clock: Clock) -> IndicatorRefresh {
        self.indicator.refresh.clone()
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let Self { group, indicator } = *self;
        indicator.node_view(
            &group.identity(),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
