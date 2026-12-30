use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use gamepad_steer_nintendo::{NINTENDO_USB_VENDOR, Nintendo};
use gamepad_steer_playstation::{PlayStation, SONY_USB_VENDOR};
use gamepad_steer_proxy::controller_family::ControllerFamily;
use gamepad_steer_steam::{STEAM_USB_VENDOR, SteamController};
use gamepad_steer_xbox::Xbox;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures, NodeStateMessage,
    group_state_changed, indicator_state_changed, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::NodeName,
    indicator_keys::controller_indicators::ControllerIndicatorKey,
    menu_handles::menu_group_keys::GamingGroupKey,
};
use sottomano_toml_config::Config;

use super::{
    ControllerInput, compositor_driving::CompositorDriving,
    connected_controller::ConnectedControllerIndicator,
    controller_battery::ControllerBatteryCharge, controller_link::ControllerLag,
    steam_firmware::SteamFirmwareUpdate, steam_radio::SteamRadioSignal,
    usb_cable::UsbCableConnection,
};
use crate::gaming_menu::{GamingInput, GamingMenu, menu_routing::GamingMenuMessage};

pub struct ControllerGroup {
    pub custody_key: String,
    pub name: NodeName,
    pub indicators: BTreeMap<ControllerIndicatorKey, Box<dyn IndicatorNode<ControllerGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone, Copy)]
pub enum ControllerIndicatorMessage {
    ToggleCompositorDriving,
    DisconnectBluetooth,
}

#[derive(Debug, Clone)]
pub enum ControllerMessage {
    Indicator(KeyedChildEvent<ControllerIndicatorKey, ControllerIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<ControllerIndicatorKey, ControllerIndicatorMessage>>
    for ControllerMessage
{
    fn from(event: KeyedChildEvent<ControllerIndicatorKey, ControllerIndicatorMessage>) -> Self {
        ControllerMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for ControllerMessage {
    fn from(message: NodeStateMessage) -> Self {
        ControllerMessage::State(message)
    }
}

impl Index<ControllerIndicatorKey> for ControllerGroup {
    type Output = dyn IndicatorNode<ControllerGroup>;

    fn index(&self, key: ControllerIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for ControllerGroup {
    type ChildKey = ControllerIndicatorKey;
    type Child = dyn IndicatorNode<ControllerGroup>;
    type ChildMessage = ControllerIndicatorMessage;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = ControllerMessage;

    fn child_keys(&self) -> impl Iterator<Item = ControllerIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for ControllerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl ControllerGroup {
    pub(crate) fn discovered_glyph() -> IconGlyph {
        Phosphor::Joystick(Weight::Regular).into()
    }

    pub(crate) fn listed_indicators(
        family: impl ControllerFamily,
    ) -> BTreeMap<ControllerIndicatorKey, Box<dyn IndicatorNode<ControllerGroup>>> {
        let indicators: [(
            ControllerIndicatorKey,
            Box<dyn IndicatorNode<ControllerGroup>>,
        ); 7] = [
            (
                ControllerIndicatorKey::Connected,
                Box::new(ConnectedControllerIndicator::from(family)),
            ),
            (
                ControllerIndicatorKey::CompositorDriving,
                Box::new(CompositorDriving::default()),
            ),
            (
                ControllerIndicatorKey::Link,
                Box::new(ControllerLag::default()),
            ),
            (
                ControllerIndicatorKey::Radio,
                Box::new(SteamRadioSignal::default()),
            ),
            (
                ControllerIndicatorKey::Battery,
                Box::new(ControllerBatteryCharge::default()),
            ),
            (
                ControllerIndicatorKey::Firmware,
                Box::new(SteamFirmwareUpdate::default()),
            ),
            (
                ControllerIndicatorKey::UsbCable,
                Box::new(UsbCableConnection::default()),
            ),
        ];
        BTreeMap::from(indicators)
    }

    #[must_use]
    pub fn new(custody_key: String, name: NodeName, family: impl ControllerFamily) -> Self {
        let state = GroupState::default();
        Self {
            custody_key,
            name,
            indicators: Self::listed_indicators(family),
            state,
        }
    }
}

impl GroupNode for ControllerGroup {
    type Parent = GamingMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, input: GamingInput<'node>) -> ControllerInput<'node> {
        input
            .readings
            .gamepad_state
            .connected_controller(&self.custody_key)
    }

    fn node_glyph(&self) -> IconGlyph {
        Self::discovered_glyph()
    }

    fn headline<'node>(
        &'node self,
        input: GamingInput<'node>,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let input = self.child_input(input);
        let connected = &self[ControllerIndicatorKey::Connected];
        GroupHeadline {
            title: self.to_string(),
            icon: self
                .node_glyph()
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(connected.pinned_view(input, config, clock).map(
                |message| {
                    ControllerMessage::Indicator(KeyedChildEvent {
                        key: ControllerIndicatorKey::Connected,
                        event: ChildEvent::Node(message),
                    })
                },
            )),
            gestures: NodeGestures::default(),
        }
    }

    fn headline_card<'node>(
        &'node self,
        input: GamingInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[ControllerIndicatorKey::Connected].hover_card(self.child_input(input), config, clock)
    }

    fn update(
        &mut self,
        group_key: &GamingGroupKey,
        message: ControllerMessage,
        _input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ControllerMessage> {
        match message {
            ControllerMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => {
                indicator_state_changed(&mut self.indicators, key, message, group_key, &self.state)
            }
            ControllerMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(_),
                ..
            }) => unreachable!("the menu handles presses on a controller"),
            ControllerMessage::State(message) => {
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: GamingInput<'_>,
        _config: &Config,
    ) -> Subscription<ControllerMessage> {
        Subscription::none()
    }

    fn parent_reading_changed(
        &mut self,
        _group_key: &GamingGroupKey,
        input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ControllerMessage> {
        let controllers = input.readings.gamepad_state.controllers_in_player_order();
        let names = NodeName::numbered_namesakes(
            controllers
                .iter()
                .map(|controller| controller.gamepad.name.clone()),
        );
        controllers
            .iter()
            .zip(names)
            .filter(|(controller, _name)| controller.link.custody_key() == self.custody_key)
            .for_each(|(_controller, name)| self.name = name);
        NodeAction::None
    }
}

impl From<KeyedGroupMessage<GamingGroupKey, ControllerMessage>> for GamingMenuMessage {
    fn from(keyed: KeyedGroupMessage<GamingGroupKey, ControllerMessage>) -> Self {
        let GamingGroupKey::Controller(custody_key) = keyed.key else {
            unreachable!("only a controller sends controller messages")
        };
        GamingMenuMessage::Controller(custody_key, keyed.message)
    }
}

impl TryFrom<GamingMenuMessage> for ControllerMessage {
    type Error = GamingMenuMessage;

    fn try_from(message: GamingMenuMessage) -> Result<Self, GamingMenuMessage> {
        match message {
            GamingMenuMessage::Controller(_custody_key, message) => Ok(message),
            other => Err(other),
        }
    }
}

impl From<ControllerInput<'_>> for ControllerGroup {
    fn from(controller: ControllerInput<'_>) -> Self {
        let custody_key = controller.link.custody_key().to_owned();
        let name = NodeName::Named(controller.gamepad.name.clone().into());
        match controller.gamepad.vendor_id {
            SONY_USB_VENDOR => ControllerGroup::new(custody_key, name, PlayStation),
            NINTENDO_USB_VENDOR => ControllerGroup::new(custody_key, name, Nintendo),
            STEAM_USB_VENDOR => ControllerGroup::new(custody_key, name, SteamController),
            _ => ControllerGroup::new(custody_key, name, Xbox),
        }
    }
}
