use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use gamepad_steer_proxy::controller_family::ControllerFamily;
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardOffer, ChildEntry, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
    HeadlineValue, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::controller_indicators::ControllerIndicatorKey,
};
use sottomano_toml_config::Config;

use super::{
    ControllerInput, compositor_driving::CompositorDriving,
    connected_controller::ConnectedControllerIndicator,
    controller_battery::ControllerBatteryCharge, controller_link::ControllerLag,
    steam_firmware::SteamFirmwareUpdate, steam_radio::SteamRadioSignal,
    usb_cable::UsbCableConnection,
};

pub struct ControllerGroup {
    pub name: NodeName,
    pub indicators: ChildNodes<ControllerGroup>,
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
    type Output = ChildEntry<ControllerGroup>;

    fn index(&self, key: ControllerIndicatorKey) -> &Self::Output {
        &self.indicators[key]
    }
}

impl PanelNode for ControllerGroup {
    type ChildKey = ControllerIndicatorKey;
    type Child = ChildEntry<ControllerGroup>;
    type ChildMessage = ControllerIndicatorMessage;
    type ChildInput<'parent> = ControllerInput<'parent>;
    type Message = ControllerMessage;

    fn child_keys(&self) -> impl Iterator<Item = ControllerIndicatorKey> {
        self.indicators.entries.keys().copied()
    }
}

impl Display for ControllerGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        self.name.fmt(formatter)
    }
}

impl ControllerGroup {
    #[must_use]
    pub fn new(custody_key: String, name: NodeName, family: impl ControllerFamily) -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::Gamepad,
            custody_key,
        ));
        Self {
            name,
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    ControllerIndicatorKey::Connected,
                    ConnectedControllerIndicator::from(family),
                )
                .quiet(
                    &state,
                    ControllerIndicatorKey::CompositorDriving,
                    CompositorDriving::default(),
                )
                .quiet(
                    &state,
                    ControllerIndicatorKey::Link,
                    ControllerLag::default(),
                )
                .quiet(
                    &state,
                    ControllerIndicatorKey::Radio,
                    SteamRadioSignal::default(),
                )
                .quiet(
                    &state,
                    ControllerIndicatorKey::Battery,
                    ControllerBatteryCharge::default(),
                )
                .quiet(
                    &state,
                    ControllerIndicatorKey::Firmware,
                    SteamFirmwareUpdate::default(),
                )
                .quiet(
                    &state,
                    ControllerIndicatorKey::UsbCable,
                    UsbCableConnection::default(),
                ),
            state,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, ControllerMessage>> {
        self.indicators
            .menu_rows(input, &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        input: ControllerInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, ControllerMessage> {
        let connected = &self[ControllerIndicatorKey::Connected];
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Joystick(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Shown(
                    connected
                        .node
                        .pinned_view(input, connected.state.indicator(), config, clock)
                        .map(|message| {
                            ControllerMessage::Indicator(KeyedChildEvent {
                                key: ControllerIndicatorKey::Connected,
                                event: ChildEvent::Node(message),
                            })
                        }),
                ),
                gestures: NodeGestures::default(),
            },
            input,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(
        &self,
        row: &NodeName,
        input: ControllerInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> CardOffer {
        let headline = NodeName::Named(ControllerIndicatorKey::Connected.to_string().into());
        self.indicators.named_card(
            self.state.headline_row(row, &headline),
            input,
            config,
            clock,
        )
    }

    pub fn update(&mut self, message: ControllerMessage) -> NodeAction<ControllerMessage> {
        match message {
            ControllerMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => self
                .indicators
                .child_state_changed(key, message, &self.state),
            ControllerMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(_),
                ..
            }) => NodeAction::None,
            ControllerMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
