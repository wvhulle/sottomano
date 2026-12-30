use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
    path::PathBuf,
};

use corredo::theming::text_color;
use iced::{Subscription, Task};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, ChildEvent, DrawPlacement, GroupHeadline, GroupNode, GroupState, HeadlineValue,
    IndicatorNode, KeyedChildEvent, KeyedGroupMessage, ListedIndicator, Liveness, NodeAction,
    NodeGestures, NodeStateMessage, NodeValue, Presence, group_state_changed,
    panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_source_value, source_subscription},
        clock::Clock,
    },
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::tailnet_indicators::TailnetIndicatorKey,
    menu_handles::menu_group_keys::NetworkGroupKey,
};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        tailscale_exit_nodes::{TailscaleExitNodes, TailscaleExitNodesSource},
        tailscale_inbound_access::{TailscaleInboundAccess, TailscaleInboundAccessSource},
        tailscale_policy_file::{TailscalePolicyFile, TailscalePolicyFileSource},
        tailscale_status::{Tailscale, TailscaleSource},
    },
    system_protocol_clients::dbus_desktop_buses::SystemBus,
};
use sottomano_toml_config::Config;

use self::{
    exit_lan_access::{ExitLanAccess, running_exit_node_choices},
    exit_node_choice::ExitNodeChoice,
    exit_nodes_problem::ExitNodesProblem,
    exit_offer::ExitOffer,
    inbound_access::InboundAccess,
    own_node::OwnNode,
    policy_file::PolicyFile,
    tailnet_membership::TailscaleMembership,
    tailnet_presses::{TailnetPress, pressed_then_refreshed},
};
use crate::network_menu::{NetworkInput, NetworkMenu, menu_routing::NetworkMenuMessage};

mod exit_lan_access;
mod exit_node_choice;
mod exit_nodes_problem;
mod exit_offer;
mod inbound_access;
mod membership_sections;
mod own_node;
mod policy_file;
mod tailnet_membership;
pub mod tailnet_presses;

pub struct TailnetGroup {
    pub tailscale: LatestSourceValue<TailscaleSource>,
    pub exit_nodes: LatestSourceValue<TailscaleExitNodesSource>,
    pub indicators: BTreeMap<TailnetIndicatorKey, Box<dyn IndicatorNode<TailnetGroup>>>,
    pub state: GroupState,
    pub system_bus: BusLink<SystemBus>,
}

#[derive(Clone, Copy)]
pub struct TailnetInput<'parent> {
    pub tailscale: &'parent LatestSourceValue<TailscaleSource>,
    pub exit_nodes: &'parent LatestSourceValue<TailscaleExitNodesSource>,
    pub system_bus: &'parent BusLink<SystemBus>,
}

#[derive(Debug, Clone)]
pub enum TailnetIndicatorMessage {
    Press(TailnetPress),
    InboundAccess(
        Result<TailscaleInboundAccess, <TailscaleInboundAccessSource as Source>::SourceError>,
    ),
    PolicyFile(Result<TailscalePolicyFile, <TailscalePolicyFileSource as Source>::SourceError>),
}

#[derive(Debug, Clone)]
pub enum TailnetMessage {
    Tailscale(Result<Tailscale, <TailscaleSource as Source>::SourceError>),
    ExitNodes(Result<TailscaleExitNodes, <TailscaleExitNodesSource as Source>::SourceError>),
    Indicator(KeyedChildEvent<TailnetIndicatorKey, TailnetIndicatorMessage>),
    State(NodeStateMessage),
}

impl From<KeyedChildEvent<TailnetIndicatorKey, TailnetIndicatorMessage>> for TailnetMessage {
    fn from(event: KeyedChildEvent<TailnetIndicatorKey, TailnetIndicatorMessage>) -> Self {
        TailnetMessage::Indicator(event)
    }
}

impl From<NodeStateMessage> for TailnetMessage {
    fn from(message: NodeStateMessage) -> Self {
        TailnetMessage::State(message)
    }
}

impl Index<TailnetIndicatorKey> for TailnetGroup {
    type Output = dyn IndicatorNode<TailnetGroup>;

    fn index(&self, key: TailnetIndicatorKey) -> &Self::Output {
        self.indicators[&key].as_ref()
    }
}

impl PanelNode for TailnetGroup {
    type ChildKey = TailnetIndicatorKey;
    type Child = dyn IndicatorNode<TailnetGroup>;
    type ChildMessage = TailnetIndicatorMessage;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetMessage;

    fn child_keys(&self) -> impl Iterator<Item = TailnetIndicatorKey> {
        self.indicators.keys().cloned()
    }
}

impl Display for TailnetGroup {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(IndicatorGroupFamily::Tailnet.title())
    }
}

#[must_use]
pub fn running_presence(tailscale: &LatestSourceValue<TailscaleSource>) -> Presence {
    match NodeValue::from(tailscale).unlisted_while_missing() {
        NodeValue::Fresh(Tailscale::Running(_)) | NodeValue::Stale(Tailscale::Running(_)) => {
            Presence::Listed
        }
        NodeValue::Missing(cause) => cause.presence(),
        NodeValue::Fresh(Tailscale::Stopped | Tailscale::Starting)
        | NodeValue::Stale(Tailscale::Stopped | Tailscale::Starting) => Presence::Unlisted,
    }
}

fn refreshed_feeds() -> Task<TailnetMessage> {
    Task::batch([
        first_source_value(TailscaleSource).map(TailnetMessage::Tailscale),
        first_source_value(TailscaleExitNodesSource).map(TailnetMessage::ExitNodes),
    ])
}

impl TailnetGroup {
    #[must_use]
    pub fn without_policy_file() -> Self {
        let state = GroupState::default();
        Self {
            tailscale: LatestSourceValue::default(),
            exit_nodes: LatestSourceValue::default(),
            indicators: {
                let indicators: [(TailnetIndicatorKey, Box<dyn IndicatorNode<TailnetGroup>>); 6] = [
                    (
                        TailnetIndicatorKey::Membership,
                        Box::new(TailscaleMembership::default()),
                    ),
                    (TailnetIndicatorKey::OwnNode, Box::new(OwnNode::default())),
                    (
                        TailnetIndicatorKey::InboundAccess,
                        Box::new(InboundAccess::default()),
                    ),
                    (
                        TailnetIndicatorKey::ExitOffer,
                        Box::new(ExitOffer::default()),
                    ),
                    (
                        TailnetIndicatorKey::ExitLanAccess,
                        Box::new(ExitLanAccess::default()),
                    ),
                    (
                        TailnetIndicatorKey::ExitNodesProblem,
                        Box::new(ExitNodesProblem::default()),
                    ),
                ];
                BTreeMap::from(indicators)
            },
            state,
            system_bus: BusLink::Connecting,
        }
    }

    #[must_use]
    pub fn with_policy_file(token_path: PathBuf) -> Self {
        let mut group = Self::without_policy_file();
        group.indicators.insert(
            TailnetIndicatorKey::PolicyFile,
            Box::new(PolicyFile::new(token_path)),
        );
        group
    }

    fn reconcile_exit_nodes(&mut self, group_key: &NetworkGroupKey) {
        let options = running_exit_node_choices(&self.exit_nodes)
            .map_or(&[][..], |exit_node_choices| {
                exit_node_choices.options.as_slice()
            });
        self.indicators.retain(|key, _entry| match key {
            TailnetIndicatorKey::ExitNode { name } => {
                options.iter().any(|option| option.name == *name)
            }
            _ => true,
        });
        options.iter().for_each(|option| {
            Self::renew_indicator(
                &mut self.indicators,
                (
                    TailnetIndicatorKey::ExitNode {
                        name: option.name.clone(),
                    },
                    Box::new(ExitNodeChoice::from(option.clone())),
                ),
                group_key,
                &self.state,
            );
        });
    }
}

impl GroupNode for TailnetGroup {
    type Parent = NetworkMenu;

    fn discovered_indicators() -> Vec<ListedIndicator> {
        vec![
            ListedIndicator::discovered(
                ExitNodeChoice::discovered_glyph(),
                "Each exit node",
                ExitNodeChoice::listed_sections(),
            )
            .pressed(&ExitNodeChoice::listed_presses()),
            ListedIndicator::discovered(
                PolicyFile::discovered_glyph(),
                "Policy file",
                PolicyFile::listed_sections(),
            ),
        ]
    }

    fn group_state(&self) -> &GroupState {
        &self.state
    }

    fn child_input<'node>(&'node self, _input: NetworkInput<'node>) -> TailnetInput<'node> {
        TailnetInput {
            tailscale: &self.tailscale,
            exit_nodes: &self.exit_nodes,
            system_bus: &self.system_bus,
        }
    }

    fn node_glyph(&self) -> IconGlyph {
        SimpleIcon::Tailscale.into()
    }

    fn headline<'node>(
        &'node self,
        input: NetworkInput<'node>,
        config: &'node Config,
        _clock: Clock,
        _placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message> {
        let _input = self.child_input(input);
        let icon = self
            .node_glyph()
            .view(config.theme.font.icon_size_px, text_color);
        GroupHeadline {
            title: self.to_string(),
            icon,
            value: HeadlineValue::Absent,
            gestures: NodeGestures::default(),
        }
    }

    fn update(
        &mut self,
        group_key: &NetworkGroupKey,
        message: TailnetMessage,
        _input: NetworkInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TailnetMessage> {
        match message {
            TailnetMessage::Tailscale(delivery) => {
                self.tailscale.receive(delivery, clock);
                NodeAction::None
            }
            TailnetMessage::ExitNodes(delivery) => {
                self.exit_nodes.receive(delivery, clock);
                self.reconcile_exit_nodes(group_key);
                NodeAction::None
            }
            TailnetMessage::Indicator(KeyedChildEvent {
                event: ChildEvent::Node(TailnetIndicatorMessage::Press(press)),
                ..
            }) => pressed_then_refreshed(press, refreshed_feeds),
            TailnetMessage::Indicator(KeyedChildEvent { key, event }) => {
                let input = TailnetInput {
                    tailscale: &self.tailscale,
                    exit_nodes: &self.exit_nodes,
                    system_bus: &self.system_bus,
                };
                Self::update_indicator(
                    &mut self.indicators,
                    KeyedChildEvent { key, event },
                    input,
                    group_key,
                    &self.state,
                    config,
                    clock,
                )
            }
            TailnetMessage::State(message) => {
                self.system_bus.adopt(&message);
                group_state_changed(&mut self.indicators, message, group_key, &mut self.state)
            }
        }
    }

    fn subscription(
        &self,
        input: NetworkInput<'_>,
        config: &Config,
    ) -> Subscription<TailnetMessage> {
        let every_key = self.indicators.keys().cloned();
        let shared_readings = match self.liveness_among(every_key, &self.state) {
            Liveness::Open | Liveness::Shown => Subscription::batch([
                source_subscription(TailscaleSource).map(TailnetMessage::Tailscale),
                source_subscription(TailscaleExitNodesSource).map(TailnetMessage::ExitNodes),
            ]),
            Liveness::Closed => Subscription::none(),
        };
        Subscription::batch([
            shared_readings,
            self.indicator_subscriptions(self.child_input(input), &self.state, config),
        ])
    }
}

impl From<KeyedGroupMessage<NetworkGroupKey, TailnetMessage>> for NetworkMenuMessage {
    fn from(keyed: KeyedGroupMessage<NetworkGroupKey, TailnetMessage>) -> Self {
        NetworkMenuMessage::Tailnet(keyed.message)
    }
}

impl TryFrom<NetworkMenuMessage> for TailnetMessage {
    type Error = NetworkMenuMessage;

    fn try_from(message: NetworkMenuMessage) -> Result<Self, NetworkMenuMessage> {
        match message {
            NetworkMenuMessage::Tailnet(message) => Ok(message),
            other => Err(other),
        }
    }
}
