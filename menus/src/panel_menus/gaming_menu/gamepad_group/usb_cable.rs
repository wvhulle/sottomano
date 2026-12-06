use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::phosphor::{Phosphor, Weight},
    hover_cards::{
        MouseGesture,
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::status_look::StatusLook,
};
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    GamepadTransport, UsbCableState,
};
use sottomano_toml_config::{Config, severity::Severity};

use crate::{
    group_indicators::{
        indicator_drawing::{IndicatorReadout, NodeIcon, ReadoutLabel},
        panel_node::{Held, Indicator, PanelNode, Press},
    },
    panel_menus::gaming_menu::gamepad_group::{GamepadInteraction, GamepadMessage},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbCableRole {
    InputAndCharging,
    ChargingOnly,
}

pub struct UsbCable {
    pub role: UsbCableRole,
    pub slot: usize,
}

impl UsbCable {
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

impl UsbCable {}

pub(super) fn usb_cable_role(transport: GamepadTransport) -> Option<UsbCableRole> {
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

impl<'model> PanelNode<'model> for UsbCable {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = Section;

    fn name(&self) -> NodeName {
        NodeName::fixed("USB cable")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Usb(Weight::Regular).into())
    }

    fn status(&self) -> StatusLook {
        match self.role {
            UsbCableRole::InputAndCharging => StatusLook::default(),
            UsbCableRole::ChargingOnly => StatusLook {
                severity: Severity::Warning,
                ..StatusLook::default()
            },
        }
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<Section> {
        self.hover_card()
    }
}

impl<'model> Indicator<'model> for UsbCable {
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
            label: match self.role {
                UsbCableRole::InputAndCharging => ReadoutLabel::Unlabeled,
                UsbCableRole::ChargingOnly => ReadoutLabel::Labeled("charging only".to_owned()),
            },
            ..IndicatorReadout::default()
        }
    }

    fn pressed(
        &self,
        _reading: &'model (),
        _config: &'model Config,
        gesture: MouseGesture,
    ) -> Press<'model, GamepadInteraction> {
        match (self.role, gesture) {
            (UsbCableRole::ChargingOnly, MouseGesture::LeftClick) => Press::Does {
                does: "disconnect Bluetooth so the cable can take over",
                interaction: GamepadInteraction::DisconnectBluetooth { slot: self.slot },
            },
            (UsbCableRole::ChargingOnly | UsbCableRole::InputAndCharging, _) => Press::Inert,
        }
    }
}
