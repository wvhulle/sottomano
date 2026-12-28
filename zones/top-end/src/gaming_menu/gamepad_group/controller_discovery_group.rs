use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::theming::text_color;
use gamepad_steer_proxy::connected_controllers::DeviceDiscovery;
use iced::Subscription;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::failure_marker,
    node_tree::{
        CardOffer, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
        IndicatorNode, KeyedChildEvent, KeyedGroupMessage, NodeAction, NodeGestures,
        NodeStateMessage, Presence, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::controller_discovery_indicators::ControllerDiscoveryIndicatorKey,
    menu_handles::menu_group_keys::GamingGroupKey,
};
use sottomano_toml_config::Config;

use super::controller_discovery_failure::{DiscoveryFailure, DiscoveryReading, FAILED_LOOK};
use crate::gaming_menu::{GamingInput, GamingMenu, menu_routing::GamingMenuMessage};

const CONTROLLER_DISCOVERY_GROUP: &str = "controller_discovery";

pub struct DiscoveryGroup {
    pub indicators:
        BTreeMap<ControllerDiscoveryIndicatorKey, Box<dyn IndicatorNode<DiscoveryGroup>>>,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum DiscoveryMessage {
    Indicator(KeyedChildEvent<ControllerDiscoveryIndicatorKey, Infallible>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<ControllerDiscoveryIndicatorKey, Infallible>> for DiscoveryMessage {
    fn from(event: KeyedChildEvent<ControllerDiscoveryIndicatorKey, Infallible>) -> Self {
        DiscoveryMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for DiscoveryMessage {
    fn from(message: NodeStateMessage) -> Self {
        DiscoveryMessage::State(message)
    }
}

impl Index<ControllerDiscoveryIndicatorKey> for DiscoveryGroup {
    type Output = dyn IndicatorNode<DiscoveryGroup>;

    fn index(&self, key: ControllerDiscoveryIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for DiscoveryGroup {
    type ChildKey = ControllerDiscoveryIndicatorKey;
    type Child = dyn IndicatorNode<DiscoveryGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent DiscoveryReading;
    type Message = DiscoveryMessage;

    fn child_keys(&self) -> impl Iterator<Item = ControllerDiscoveryIndicatorKey> {
        self.indicators.keys().copied()
    }
}

impl Display for DiscoveryGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerDiscoveryIndicatorKey::Failure.fmt(formatter)
    }
}

impl Default for DiscoveryGroup {
    fn default() -> Self {
        let state = GroupState::from(IndicatorGroupKey::durable(
            IndicatorGroupFamily::Gamepad,
            CONTROLLER_DISCOVERY_GROUP,
        ));
        Self {
            indicators: {
                let indicators: [(
                    ControllerDiscoveryIndicatorKey,
                    Box<dyn IndicatorNode<DiscoveryGroup>>,
                ); 1] = [(
                    ControllerDiscoveryIndicatorKey::Failure,
                    Box::new(DiscoveryFailure::default()),
                )];
                BTreeMap::from(indicators)
            },
            state,
        }
    }
}

impl GroupNode for DiscoveryGroup {
    type Parent = GamingMenu;

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn presence(&self, input: GamingInput<'_>) -> Presence {
        match input.readings.gamepad_state.device_discovery() {
            DeviceDiscovery::Stopped => Presence::Listed,
            DeviceDiscovery::Watching => Presence::Unlisted,
        }
    }

    fn child_input<'node>(&'node self, input: GamingInput<'node>) -> &'node DiscoveryReading {
        &input.readings.gamepad_state.discovery
    }

    fn headline<'node>(
        &'node self,
        _input: GamingInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        GroupHeadline {
            title: self.to_string(),
            icon: IconGlyph::from(Phosphor::Joystick(Weight::Regular))
                .view(config.theme.font.icon_size_px, text_color),
            value: HeadlineValue::Shown(failure_marker(config, FAILED_LOOK)),
            gestures: NodeGestures::default(),
        }
    }
    fn headline_card<'node>(
        &'node self,
        input: GamingInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self[ControllerDiscoveryIndicatorKey::Failure].hover_card(
            self.child_input(input),
            config,
            clock,
        )
    }

    fn update(
        &mut self,
        message: DiscoveryMessage,
        _input: GamingInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<DiscoveryMessage> {
        match message {
            DiscoveryMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => Self::indicator_state_changed(&mut self.indicators, key, message, &self.state),
            DiscoveryMessage::State(message) => {
                Self::group_state_changed(&mut self.indicators, message, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        _input: GamingInput<'_>,
        _config: &Config,
    ) -> Subscription<DiscoveryMessage> {
        Subscription::none()
    }
}

impl From<KeyedGroupMessage<GamingGroupKey, DiscoveryMessage>> for GamingMenuMessage {
    fn from(keyed: KeyedGroupMessage<GamingGroupKey, DiscoveryMessage>) -> Self {
        GamingMenuMessage::ControllerDiscovery(keyed.message)
    }
}

impl TryFrom<GamingMenuMessage> for DiscoveryMessage {
    type Error = GamingMenuMessage;

    fn try_from(message: GamingMenuMessage) -> Result<Self, GamingMenuMessage> {
        match message {
            GamingMenuMessage::ControllerDiscovery(message) => Ok(message),
            other => Err(other),
        }
    }
}
