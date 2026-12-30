use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::ControlledValue,
    press_actions::{MouseGesture, PressAction},
};
use gamepad_steer_proxy::connected_gamepads::UsbCableRole;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    ChildState, GestureResponse, IndicatorNode, NodeGestures, Presence, PressStates, SectionNode,
    panel_node::PanelNode,
    press_states::{PressNode, PressOffer},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, SectionBody, SectionContent, dictionary_table},
        value_cells::LabeledValue,
    },
    indicator_keys::controller_indicators::ControllerIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
        themed_text::panel_text,
    },
};
use sottomano_toml_config::{Config, severity::Severity};

use super::{ControllerGroup, ControllerIndicatorMessage, ControllerInput};
pub struct UsbCable {
    pub role: UsbCableRole,
}

impl UsbCable {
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
}

impl From<&UsbCable> for SectionBody {
    fn from(usb_cable: &UsbCable) -> Self {
        match usb_cable.role {
            UsbCableRole::InputAndCharging => {
                SectionBody::from(dictionary_table([LabeledValue::new(
                    "Carries",
                    "input and charging",
                )]))
            }
            UsbCableRole::ChargingOnly => SectionBody {
                caption: Caption::Captioned(
                    "The controller was already connected over Bluetooth when the cable was \
                     plugged in, so the kernel ignored the cable. Press to disconnect Bluetooth, \
                     then plug the cable in again."
                        .into(),
                ),
                content: SectionContent::Table(dictionary_table([LabeledValue::new(
                    "Carries",
                    "charging only",
                )
                .level(Severity::Warning)])),
            },
        }
    }
}

pub struct UsbCableConnection {
    pub state: ChildState,
    pub sections: BTreeMap<UsbCableSection, SectionNode<UsbCableConnection>>,
    pub press_states: PressStates<UsbCableConnection, ()>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum UsbCableSection {
    Connection,
}

impl Default for UsbCableConnection {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([(
                UsbCableSection::Connection,
                SectionNode::<UsbCableConnection>::listed(
                    "Connection",
                    |_node, input, _config, _clock| {
                        input.gamepad_state.controllers.titled_section(
                            "Connection",
                            |_| match input.link.transport.usb_cable_role() {
                                Some(role) => SectionBody::from(&UsbCable { role }),
                                None => SectionBody::from(dictionary_table([])),
                            },
                        )
                    },
                ),
            )]),
            press_states: PressStates {
                current: |_node, input| match input.link.transport.usb_cable_role() {
                    Some(UsbCableRole::ChargingOnly) => PressOffer::Offered(()),
                    Some(UsbCableRole::InputAndCharging) | None => PressOffer::Unoffered,
                },
                presses: BTreeMap::from([(
                    (),
                    vec![PressNode {
                        gesture: MouseGesture::LeftClick,
                        does: "disconnect Bluetooth so the cable can take over",
                        respond: |_node: &UsbCableConnection, (), _input, _config| {
                            GestureResponse::Sends(ControllerIndicatorMessage::DisconnectBluetooth)
                        },
                    }],
                )]),
            },
        }
    }
}

impl Display for UsbCableConnection {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerIndicatorKey::UsbCable.fmt(formatter)
    }
}

impl Index<UsbCableSection> for UsbCableConnection {
    type Output = SectionNode<UsbCableConnection>;

    fn index(&self, section: UsbCableSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for UsbCableConnection {
    type ChildKey = UsbCableSection;
    type Child = SectionNode<UsbCableConnection>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = ControllerIndicatorMessage;

    fn child_keys(&self) -> impl Iterator<Item = UsbCableSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<ControllerGroup> for UsbCableConnection {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn presence(&self, input: ControllerInput<'_>, _clock: Clock) -> Presence {
        match input.link.transport.usb_cable_role() {
            Some(_) => Presence::Listed,
            None => Presence::Unlisted,
        }
    }
    fn node_glyph(&self) -> IconGlyph {
        Phosphor::Usb(Weight::Regular).into()
    }

    fn icon<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, ControllerIndicatorMessage> {
        let look = match input.link.transport.usb_cable_role() {
            Some(role) => UsbCable { role }.status_look(),
            None => StatusLook::default(),
        };
        status_glyph(self.node_glyph(), look, config.theme.font.icon_size_px)
    }
    fn value<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ControllerIndicatorMessage> {
        let Some(cable) = input
            .link
            .transport
            .usb_cable_role()
            .map(|role| UsbCable { role })
        else {
            return ControlledValue::Absent;
        };
        match cable.label() {
            Some(label) => ControlledValue::Uncontrolled(
                panel_text(&config.theme.font, label)
                    .style(cable.status_look().text_style())
                    .into(),
            ),
            None => ControlledValue::Absent,
        }
    }

    fn gestures<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ControllerIndicatorMessage> {
        self.press_states.offered(self, input, config)
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }
}
