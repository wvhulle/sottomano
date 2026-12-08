use corredo::popovers::{MenuRow, MenuRowContent};
use iced::{Element, widget::Space};
use sottomano_panel_nodes::group_indicators::{
    indicator_alert::NodeAlert,
    node_tree::{
        CardedNode, DrawPlacement, GroupState, IndicatorState, NodeAction, NodeStateMessage,
        PanelItem, PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{
            Section, SectionBadge, SectionBody, dictionary_table,
            hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph, menu_row_metrics::menu_metrics, status_look::StatusLook,
        themed_text::panel_text,
    },
};
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    ConnectedGamepad, GamepadPower, GamepadTransport, PhysicalGamepadLink,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::ControllerRowFromParent;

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
    pub fn alert<Message>(&self) -> NodeAlert<Message> {
        NodeAlert::from(match self.battery_level() {
            BatteryLevel::Low => Severity::Warning,
            BatteryLevel::Comfortable => Severity::Normal,
        })
    }

    fn glyph(&self) -> Phosphor {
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
    }

    fn status_look(&self) -> StatusLook {
        StatusLook::default()
    }

    fn label(&self) -> Option<String> {
        match self.power {
            GamepadPower::Discharging(percent) | GamepadPower::Charging(percent) => {
                Some(format!("{percent}%"))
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
        .level(if controller_battery.battery_level() == BatteryLevel::Low {
            Severity::Warning
        } else {
            Severity::Normal
        })]))
    }
}

pub(super) const CONTROLLER_BATTERY_NAME: &str = "Controller battery";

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

pub struct ControllerBatteryRow {
    pub state: IndicatorState,
}

impl ControllerBatteryRow {}

impl PanelNode for ControllerBatteryRow {
    type Message = NodeStateMessage;
    type FromParent<'parent> = ControllerRowFromParent<'parent>;
    type ParentState<'parent> = &'parent GroupState;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        parent_state: Self::ParentState<'node>,
    ) -> Element<'node, NodeStateMessage> {
        let Some(shown) = ControllerBattery::shown_battery(from_parent.gamepad, from_parent.link)
        else {
            return Space::new().into();
        };
        let glyph = shown.glyph();
        let look = shown.status_look();
        let label = shown.label();
        let icon_size_px = config.theme.font.icon_size_px;
        let value = move || -> Element<'node, NodeStateMessage> {
            match label.clone() {
                Some(label) => panel_text(&config.theme.font, label)
                    .style(look.text_style())
                    .into(),
                None => Space::new().into(),
            }
        };
        match placement {
            DrawPlacement::MenuRow(layout) | DrawPlacement::MenuHeader(layout) => {
                let menu_row = MenuRow::new(
                    MenuRowContent::new(self.name().to_string())
                        .icon(move |engagement| {
                            status_glyph(
                                IconGlyph::from(glyph),
                                look.engaged_as(engagement),
                                icon_size_px,
                            )
                        })
                        .value(value())
                        .toggles(self.state.toggles(config, parent_state)),
                );
                menu_row.view(layout, menu_metrics(config))
            }
            DrawPlacement::PanelItem => {
                PanelItem::new(status_glyph(IconGlyph::from(glyph), look, icon_size_px))
                    .value(value())
                    .view(&self.state, parent_state, config)
            }
            DrawPlacement::Handle(_) => value(),
        }
    }

    fn update(
        &mut self,
        message: NodeStateMessage,
        _config: &Config,
        _clock: Clock,
        parent_state: Self::ParentState<'_>,
    ) -> NodeAction<NodeStateMessage> {
        self.state.update(message, parent_state)
    }
}

impl CardedNode for ControllerBatteryRow {
    fn name(&self) -> NodeName {
        NodeName::fixed(CONTROLLER_BATTERY_NAME)
    }

    fn hover_card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> HoverCard {
        let sections = {
            ControllerBattery::shown_battery(from_parent.gamepad, from_parent.link).map(|battery| {
                Section {
                    title: "Charge",
                    badge: SectionBadge::ShellBuilt,
                    body: SectionBody::from(&battery),
                }
            })
        };
        self.gestures(config, from_parent).hover_card(sections)
    }
}
