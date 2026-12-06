use sottomano_surfaces::indicator_group_identity::NodeName;
use sottomano_system_readings::gamepad_controller_input::evdev_gamepad_devices::InputRoute;

use crate::{
    group_indicators::{
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, PanelNode, SharedSource},
        toggle_control::ToggleIndicator,
    },
    panel_menus::{
        Clock, Config, IndicatorGroupFamily, IndicatorGroupIdentity,
        gaming_menu::{
            ErasedNode, GamepadGroup, Phosphor, Weight,
            gamepad_group::{
                ConnectedGamepad, GamepadBindingsConfig, GamepadInteraction, GamepadMessage,
                GamepadTransport, IndicatorGroup, PhysicalGamepadLink,
                compositor_driving::compositor_driving_toggle,
                connected_controller::ConnectedController,
                controller_battery::ControllerBattery,
                controller_custody_key,
                steam_firmware::SteamFirmware,
                steam_radio::SteamRadio,
                usb_cable::{UsbCable, usb_cable_role},
            },
        },
    },
};

#[derive(Clone, Copy)]
pub struct ControllerGroup<'model> {
    pub gamepad_group: &'model GamepadGroup,
    pub gamepad: &'model ConnectedGamepad,
    pub link: &'model PhysicalGamepadLink,
    pub bindings: &'model GamepadBindingsConfig,
    pub position: usize,
}

impl<'model> ControllerGroup<'model> {
    fn connected_controller(&self) -> ConnectedController<'model> {
        ConnectedController {
            gamepad: self.gamepad,
            bindings: self.bindings,
            custody: self.gamepad_group.controller_custody(self.gamepad.slot),
            marking: self
                .gamepad_group
                .controller_marking(self.gamepad, self.link),
        }
    }
}

impl<'model> PanelNode<'model> for ControllerGroup<'model> {
    type Message = GamepadMessage;
    type Interaction = GamepadInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::numbered_namesakes(
            self.gamepad_group
                .controllers_in_player_order()
                .iter()
                .map(|(gamepad, _)| gamepad.name.clone()),
        )
        .into_iter()
        .nth(self.position)
        .expect("every listed controller has a group title")
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(Phosphor::Joystick(Weight::Regular).into())
    }

    fn children(&self, _config: &'model Config, clock: Clock) -> Vec<ErasedNode<'model>> {
        let gamepad_group = self.gamepad_group;
        let link = self.link;
        let slot = self.gamepad.slot;
        let kernel_link = (!matches!(link.transport, GamepadTransport::Bluetooth { .. })
            && link.input_route == InputRoute::Kernel)
            .then(|| ErasedIndicator(gamepad_group.controller_link(slot, link, clock.wall)).into());
        [
            ErasedIndicator(self.connected_controller()).into(),
            ErasedIndicator(ToggleIndicator {
                toggle: compositor_driving_toggle(gamepad_group.controller_custody(slot)),
                interaction: GamepadInteraction::ToggleCompositorDriving { slot },
                card: gamepad_group.compositor_driving_hover_card(slot),
            })
            .into(),
        ]
        .into_iter()
        .chain(kernel_link)
        .chain(SteamRadio::measured(link).map(|radio| ErasedIndicator(radio).into()))
        .chain(
            ControllerBattery::shown_battery(self.gamepad, link)
                .map(|battery| ErasedIndicator(battery).into()),
        )
        .chain(SteamFirmware::pending(link).map(|firmware| ErasedIndicator(firmware).into()))
        .chain(
            usb_cable_role(link.transport)
                .map(|role| ErasedIndicator(UsbCable { role, slot }).into()),
        )
        .chain([SharedSource::listed(
            "controller link",
            GamepadGroup::link_sources,
        )])
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for ControllerGroup<'model> {
    type Headline = ErasedIndicator<ConnectedController<'model>>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::durable(
            IndicatorGroupFamily::Gamepad,
            controller_custody_key(self.link).to_owned(),
        )
    }

    fn headline(&self) -> ErasedIndicator<ConnectedController<'model>> {
        ErasedIndicator(self.connected_controller())
    }
}
