use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
    path::PathBuf,
};

use corredo::{
    popovers::{MenuItem, MenuRowLayout},
    theming::text_color,
};
use iced::{Element, Subscription, Task};
use sottomano_panel_nodes::group_indicators::node_tree::{
    BusLink, CardOffer, ChildEvent, ChildNodes, DrawPlacement, GroupHeadline, GroupState,
    HeadlineValue, IndicatorNode, KeyedChildEvent, Liveness, NodeAction, NodeGestures,
    NodeStateMessage, NodeValue, Presence, panel_node::PanelNode,
};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_source_value, source_subscription},
        clock::Clock,
    },
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    hover_cards::latest_source_value::LatestSourceValue,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupKey, NodeName},
    indicator_keys::tailnet_indicators::TailnetIndicatorKey,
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
    pub indicators: ChildNodes<TailnetGroup>,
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
        &self.indicators[key]
    }
}

impl PanelNode for TailnetGroup {
    type ChildKey = TailnetIndicatorKey;
    type Child = dyn IndicatorNode<TailnetGroup>;
    type ChildMessage = TailnetIndicatorMessage;
    type ChildInput<'parent> = TailnetInput<'parent>;
    type Message = TailnetMessage;

    fn child_keys(&self) -> impl Iterator<Item = TailnetIndicatorKey> {
        self.indicators.entries.keys().cloned()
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
        let state = GroupState::from(IndicatorGroupKey::sole(IndicatorGroupFamily::Tailnet));
        Self {
            tailscale: LatestSourceValue::default(),
            exit_nodes: LatestSourceValue::default(),
            indicators: ChildNodes::default()
                .quiet(
                    &state,
                    TailnetIndicatorKey::Membership,
                    TailscaleMembership::default(),
                )
                .quiet(&state, TailnetIndicatorKey::OwnNode, OwnNode::default())
                .quiet(
                    &state,
                    TailnetIndicatorKey::InboundAccess,
                    InboundAccess::default(),
                )
                .quiet(&state, TailnetIndicatorKey::ExitOffer, ExitOffer::default())
                .quiet(
                    &state,
                    TailnetIndicatorKey::ExitLanAccess,
                    ExitLanAccess::default(),
                )
                .quiet(
                    &state,
                    TailnetIndicatorKey::ExitNodesProblem,
                    ExitNodesProblem::default(),
                ),
            state,
            system_bus: BusLink::Connecting,
        }
    }

    #[must_use]
    pub fn with_policy_file(token_path: PathBuf) -> Self {
        let mut group = Self::without_policy_file();
        group.indicators.renew_quiet(
            &group.state,
            TailnetIndicatorKey::PolicyFile,
            PolicyFile::new(token_path),
        );
        group
    }

    fn input(&self) -> TailnetInput<'_> {
        TailnetInput {
            tailscale: &self.tailscale,
            exit_nodes: &self.exit_nodes,
            system_bus: &self.system_bus,
        }
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, TailnetMessage>> {
        self.indicators
            .menu_rows(self.input(), &self.state, config, clock, layout)
    }

    #[must_use]
    pub fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, TailnetMessage> {
        let input = self.input();
        let icon =
            IconGlyph::from(SimpleIcon::Tailscale).view(config.theme.font.icon_size_px, text_color);
        self.indicators.group_view(
            GroupHeadline {
                title: self.to_string(),
                icon,
                value: HeadlineValue::Absent,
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
    pub fn card(&self, row: &NodeName, config: &Config, clock: Clock) -> CardOffer {
        self.indicators.named_card(row, self.input(), config, clock)
    }

    fn reconcile_exit_nodes(&mut self) {
        let options = running_exit_node_choices(&self.exit_nodes)
            .map_or(&[][..], |exit_node_choices| {
                exit_node_choices.options.as_slice()
            });
        self.indicators.entries.retain(|key, _entry| match key {
            TailnetIndicatorKey::ExitNode { name } => {
                options.iter().any(|option| option.name == *name)
            }
            _ => true,
        });
        options.iter().for_each(|option| {
            self.indicators.renew_quiet(
                &self.state,
                TailnetIndicatorKey::ExitNode {
                    name: option.name.clone(),
                },
                ExitNodeChoice::from(option.clone()),
            );
        });
    }

    pub fn update(
        &mut self,
        message: TailnetMessage,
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
                self.reconcile_exit_nodes();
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
                self.indicators
                    .update(key, event, input, &self.state, config, clock)
            }
            TailnetMessage::State(message) => {
                self.system_bus.adopt(&message);
                self.indicators.state_changed(message, &mut self.state)
            }
        }
    }

    pub fn subscription(&self, config: &Config) -> Subscription<TailnetMessage> {
        let every_key = self.indicators.entries.keys().cloned();
        let shared_readings = match self.indicators.liveness_among(every_key, &self.state) {
            Liveness::Open | Liveness::Shown => Subscription::batch([
                source_subscription(TailscaleSource).map(TailnetMessage::Tailscale),
                source_subscription(TailscaleExitNodesSource).map(TailnetMessage::ExitNodes),
            ]),
            Liveness::Closed => Subscription::none(),
        };
        Subscription::batch([
            shared_readings,
            self.indicators
                .subscription(self.input(), &self.state, config),
        ])
    }
}
