use corredo::{
    popovers::{MenuRow, MenuRowContent},
    press_actions::MouseGesture,
};
use iced::{Element, widget::Space};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Section, SectionWidget, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_group_identity::NodeName,
    shell_theme::{
        engaged_looks::status_glyph,
        menu_row_metrics::menu_metrics,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::{
    GamepadTransport, UsbCableState,
};
use sottomano_toml_config::{Config, severity::Severity};

use super::ControllerRowInput;
use crate::group_indicators::node_tree::{
    GestureResponse, HoverCarded, IndicatorState, NodeAction, NodeCard, NodeGesture, NodeGestures,
    NodePlace, NodeStateMessage, PanelItem, PanelNode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbCableRole {
    InputAndCharging,
    ChargingOnly,
}

pub(super) const USB_CABLE_NAME: &str = "USB cable";

pub struct UsbCable {
    pub role: UsbCableRole,
    pub slot: usize,
}

impl UsbCable {
    fn glyph(&self) -> Phosphor {
        Phosphor::Usb(Weight::Regular)
    }

    fn status_look(&self) -> StatusLook {
        match self.role {
            UsbCableRole::InputAndCharging => StatusLook::default(),
            UsbCableRole::ChargingOnly => StatusLook {
                activity: Activity::On,
                severity: Severity::Warning,
            },
        }
    }

    fn label(&self) -> Option<String> {
        match self.role {
            UsbCableRole::InputAndCharging => None,
            UsbCableRole::ChargingOnly => Some("charging only".to_owned()),
        }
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

#[derive(Debug, Clone)]
pub enum UsbCableMessage {
    DisconnectBluetooth,
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for UsbCableMessage {
    fn from(message: NodeStateMessage) -> Self {
        UsbCableMessage::State(message)
    }
}

pub struct UsbCableRow {
    pub state: IndicatorState,
}

impl UsbCableRow {}

impl PanelNode for UsbCableRow {
    type Message = UsbCableMessage;
    type Input<'input> = ControllerRowInput<'input>;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: ControllerRowInput<'node>,
    ) -> Element<'node, UsbCableMessage> {
        let Some(shown) = usb_cable_role(input.link.transport).map(|role| UsbCable {
            role,
            slot: input.gamepad.slot,
        }) else {
            return Space::new().into();
        };
        let glyph = shown.glyph();
        let look = shown.status_look();
        let label = shown.label();
        let icon_size_px = config.theme.font.icon_size_px;
        let value = move || -> Element<'node, UsbCableMessage> {
            match label.clone() {
                Some(label) => panel_text(&config.theme.font, label)
                    .style(look.text_style())
                    .into(),
                None => Space::new().into(),
            }
        };
        match input.place {
            NodePlace::MenuRow(layout) | NodePlace::MenuHeader(layout) => {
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
                        .toggles(self.state.toggles(config)),
                );
                self.gestures(config, input)
                    .menu_row(menu_row)
                    .view(layout, menu_metrics(config))
            }
            NodePlace::PanelItem => {
                PanelItem::new(status_glyph(IconGlyph::from(glyph), look, icon_size_px))
                    .value(value())
                    .pressed_by(self.gestures(config, input))
                    .view(&self.state, config)
            }
            NodePlace::Handle(_) => value(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _config: &'node Config,
        input: ControllerRowInput<'node>,
    ) -> NodeGestures<'node, UsbCableMessage> {
        match usb_cable_role(input.link.transport) {
            Some(UsbCableRole::ChargingOnly) => NodeGestures {
                gestures: vec![NodeGesture {
                    gesture: MouseGesture::LeftClick,
                    does: "disconnect Bluetooth so the cable can take over".into(),
                    response: GestureResponse::Sends(UsbCableMessage::DisconnectBluetooth),
                }],
            },
            Some(UsbCableRole::InputAndCharging) | None => NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        message: UsbCableMessage,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<UsbCableMessage> {
        match message {
            UsbCableMessage::State(message) => self.state.update(message),
            UsbCableMessage::DisconnectBluetooth => NodeAction::None,
        }
    }
}

impl HoverCarded for UsbCableRow {
    type CardInput<'input> = ControllerRowInput<'input>;

    fn name(&self) -> NodeName {
        NodeName::fixed(USB_CABLE_NAME)
    }

    fn card<'node>(
        &'node self,
        config: &'node Config,
        _clock: Clock,
        input: Self::CardInput<'node>,
    ) -> NodeCard {
        let sections = {
            usb_cable_role(input.link.transport).map_or_else(Vec::new, |role| {
                UsbCable {
                    role,
                    slot: input.gamepad.slot,
                }
                .hover_card()
            })
        };
        NodeCard::described(sections, &self.gestures(config, input))
    }
}
