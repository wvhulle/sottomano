use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use corredo::{
    popovers::{ControlledValue, MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::Element;
use sottomano_panel_nodes::group_indicators::{
    indicator_drawing::failure_marker,
    node_tree::{
        CardOffer, ChildEvent, ChildNodes, ChildState, DrawPlacement, GroupHeadline, GroupState,
        HeadlineValue, IndicatorNode, KeyedChildEvent, NodeAction, NodeGestures, NodeStateMessage,
        Presence, SectionNode, panel_node::PanelNode,
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{
        icon_glyph::IconGlyph,
        phosphor::{Phosphor, Weight},
    },
    hover_cards::{
        hover_card_body::{Caption, Section, SectionBody, SectionContent},
        latest_source_value::LatestSourceValue,
    },
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey},
    indicator_keys::controller_discovery_indicators::ControllerDiscoveryIndicatorKey,
    shell_theme::{
        engaged_looks::status_glyph,
        status_look::{Activity, StatusLook},
    },
};
use sottomano_system_readings::gamepad_steer_properties::DeviceDiscoverySource;
use sottomano_toml_config::{Config, severity::Severity};

const CONTROLLER_DISCOVERY_GROUP: &str = "controller_discovery";

const FAILED_LOOK: StatusLook = StatusLook {
    activity: Activity::Off,
    severity: Severity::Critical,
};

type DiscoveryReading = LatestSourceValue<DeviceDiscoverySource>;

pub struct DiscoveryFailure {
    pub state: ChildState,
    pub sections: BTreeMap<DiscoveryFailureSection, SectionNode<DiscoveryFailure>>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiscoveryFailureSection {
    Error,
    Hotplug,
}

impl Default for DiscoveryFailure {
    fn default() -> Self {
        Self {
            state: ChildState::default(),
            sections: BTreeMap::from([
                (
                    DiscoveryFailureSection::Error,
                    SectionNode::<DiscoveryFailure>::listed(
                        "Error",
                        |_node, discovery, _config, _clock| {
                            discovery.titled_section("Error", |_| SectionBody {
                                caption: Caption::Uncaptioned,
                                content: SectionContent::Paragraph(
                                    "gamepad-steer stopped watching for controllers".to_owned(),
                                ),
                            })
                        },
                    ),
                ),
                (
                    DiscoveryFailureSection::Hotplug,
                    SectionNode {
                        title: "Hotplug",
                        presence: |_node: &DiscoveryFailure, discovery| match discovery
                            .get()
                            .and_then(|discovery| discovery.note())
                        {
                            Some(_) => Presence::Listed,
                            None => Presence::Unlisted,
                        },
                        draw: |_node, discovery, _config, _clock| match discovery
                            .get()
                            .and_then(|discovery| discovery.note())
                        {
                            Some(note) => Section::from(note),
                            None => {
                                Section::note("Hotplug", "gamepad-steer watches for controllers")
                            }
                        },
                    },
                ),
            ]),
        }
    }
}

impl Display for DiscoveryFailure {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        ControllerDiscoveryIndicatorKey::Failure.fmt(formatter)
    }
}

impl Index<DiscoveryFailureSection> for DiscoveryFailure {
    type Output = SectionNode<DiscoveryFailure>;

    fn index(&self, section: DiscoveryFailureSection) -> &Self::Output {
        &self.sections[&section]
    }
}

impl PanelNode for DiscoveryFailure {
    type ChildKey = DiscoveryFailureSection;
    type Child = SectionNode<DiscoveryFailure>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent DiscoveryReading;
    type Message = Infallible;

    fn child_keys(&self) -> impl Iterator<Item = DiscoveryFailureSection> {
        self.sections.keys().copied()
    }
}

impl IndicatorNode<DiscoveryGroup> for DiscoveryFailure {
    fn state(&self) -> &ChildState {
        &self.state
    }

    fn state_mut(&mut self) -> &mut ChildState {
        &mut self.state
    }

    fn icon<'node>(
        &'node self,
        _discovery: &'node DiscoveryReading,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Infallible> {
        status_glyph(
            Phosphor::GameController(Weight::Regular).into(),
            FAILED_LOOK,
            config.theme.font.icon_size_px,
        )
    }

    fn value<'node>(
        &'node self,
        _discovery: &'node DiscoveryReading,
        config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Infallible> {
        ControlledValue::Uncontrolled(failure_marker(config, FAILED_LOOK))
    }
}

pub struct DiscoveryGroup {
    pub indicators: ChildNodes<DiscoveryGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for DiscoveryGroup {
    type ChildKey = ControllerDiscoveryIndicatorKey;
    type Child = dyn IndicatorNode<DiscoveryGroup>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = &'parent DiscoveryReading;
    type Message = DiscoveryMessage;

    fn child_keys(&self) -> impl Iterator<Item = ControllerDiscoveryIndicatorKey> {
        self.indicators.entries.keys().copied()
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
            indicators: ChildNodes::default().quiet(
                &state,
                ControllerDiscoveryIndicatorKey::Failure,
                DiscoveryFailure::default(),
            ),
            state,
        }
    }
}

impl DiscoveryGroup {
    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        discovery: &'node DiscoveryReading,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, DiscoveryMessage>> {
        self.indicators
            .menu_rows(discovery, &self.state, config, clock, layout)
    }

    pub fn view<'node>(
        &'node self,
        discovery: &'node DiscoveryReading,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, DiscoveryMessage> {
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon: IconGlyph::from(Phosphor::Joystick(Weight::Regular))
                    .view(config.theme.font.icon_size_px, text_color),
                value: HeadlineValue::Shown(failure_marker(config, FAILED_LOOK)),
                gestures: NodeGestures::default(),
            },
            discovery,
            &self.state,
            config,
            clock,
            placement,
        )
    }

    #[must_use]
    pub fn card(&self, discovery: &DiscoveryReading, config: &Config, clock: Clock) -> CardOffer {
        self[ControllerDiscoveryIndicatorKey::Failure].hover_card(discovery, config, clock)
    }

    pub fn update(&mut self, message: DiscoveryMessage) -> NodeAction<DiscoveryMessage> {
        match message {
            DiscoveryMessage::Indicator(KeyedChildEvent {
                key,
                event: ChildEvent::State(message),
            }) => self
                .indicators
                .child_state_changed(key, message, &self.state),
            DiscoveryMessage::State(message) => {
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }
}
