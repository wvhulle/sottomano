use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        hover_card_body::{
            Section, SectionWidget, dictionary_table, hover_card_source_delivery::HoverCard,
        },
        value_cells::LabeledValue,
    },
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    GamepadTransport, PhysicalGamepadLink, UsbCableState,
};
use sottomano_toml_config::severity::Severity;

use super::GamepadInteraction;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_drawing::{IndicatorReadout, ReadoutBadge, ReadoutGauge, ReadoutLabel},
        indicator_group_content::GroupEvent,
        panel_node::{BoxedNode, Liveness, NodeAlerts, NodeKey, NodePlacement, PanelNode},
    },
    panel_menus::{
        gaming_menu::gamepad_group::ControllerGroupNode, menu_routing::PanelMenusMessage,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbCableRole {
    InputAndCharging,
    ChargingOnly,
}

pub struct UsbCableIndicator {
    pub role: UsbCableRole,
}

impl UsbCableIndicator {
    pub fn indicator<'indicator>(self) -> GroupIndicator<'indicator> {
        let (label, state) = match self.role {
            UsbCableRole::InputAndCharging => (ReadoutLabel::Unlabeled, StatusLook::default()),
            UsbCableRole::ChargingOnly => (
                ReadoutLabel::Labeled("charging only".to_owned()),
                StatusLook {
                    severity: Severity::Warning,
                    ..StatusLook::default()
                },
            ),
        };
        GroupIndicator::glyph_only("USB cable", Phosphor::Usb(Weight::Regular).into())
            .with_status_look(state)
            .with_readout(IndicatorReadout {
                label,
                gauge: ReadoutGauge::Ungauged,
                badge: ReadoutBadge::Unbadged,
            })
            .with_hover_card(Box::new(move |_| self.hover_card()))
    }

    pub fn hover_card(&self) -> Vec<Section> {
        match self.role {
            UsbCableRole::InputAndCharging => {
                vec![Section::new(
                    "Connection",
                    dictionary_table([LabeledValue::new("Carries", "input and charging")]),
                )]
            }
            UsbCableRole::ChargingOnly => vec![
                Section::new(
                    "Connection",
                    dictionary_table([
                        LabeledValue::new("Carries", "charging only").level(Severity::Warning)
                    ]),
                ),
                Section::new(
                    "Input still goes over Bluetooth",
                    SectionWidget::paragraph(
                        "The controller was already connected over Bluetooth when the cable was \
                         plugged in, so the kernel ignored the cable. Press to disconnect \
                         Bluetooth, then plug the cable in again."
                            .to_owned(),
                    ),
                ),
            ],
        }
    }
}

impl UsbCableIndicator {
    pub(super) fn cable_rows(slot: usize, link: &PhysicalGamepadLink) -> Vec<GroupIndicator<'_>> {
        let Some(cable_role) = usb_cable_role(link.transport) else {
            return Vec::new();
        };
        let cable_indicator = UsbCableIndicator { role: cable_role }.indicator();
        vec![match cable_role {
            UsbCableRole::ChargingOnly => cable_indicator.on_press(
                "disconnect Bluetooth so the cable can take over",
                GamepadInteraction::DisconnectBluetooth { slot },
            ),
            UsbCableRole::InputAndCharging => cable_indicator,
        }]
    }
}

fn usb_cable_role(transport: GamepadTransport) -> Option<UsbCableRole> {
    match transport {
        GamepadTransport::Usb => Some(UsbCableRole::InputAndCharging),
        GamepadTransport::Bluetooth {
            usb_cable: UsbCableState::IgnoredByKernel,
        } => Some(UsbCableRole::ChargingOnly),
        GamepadTransport::Bluetooth {
            usb_cable: UsbCableState::Absent,
        }
        | GamepadTransport::SteamDongle
        | GamepadTransport::Other => None,
    }
}

pub struct UsbCableRow<'model> {
    pub group: ControllerGroupNode<'model>,
    pub indicator: GroupIndicator<'model>,
}

impl<'model> PanelNode<'model> for UsbCableRow<'model> {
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
