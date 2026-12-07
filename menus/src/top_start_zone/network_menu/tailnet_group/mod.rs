use std::path::PathBuf;

use corredo::{
    popovers::{MenuRow, MenuRowContent, MenuRowEmphasis},
    theming::text_color,
};
use iced::{
    Alignment, Element, Subscription, Task,
    widget::{Row, Space},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::{icon_glyph::IconGlyph, simple_icons::SimpleIcon},
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::menu_row_metrics::menu_metrics,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{tailscale_exit_nodes::TailscaleExitNodes, tailscale_status::Tailscale},
};
use sottomano_toml_config::Config;

use self::{
    exit_node_rows::{ExitNodeRows, ExitNodeRowsMessage},
    exit_offer::ExitOffer,
    inbound_access::{InboundAccess, InboundAccessMessage},
    own_node::OwnNode,
    policy_file::{PolicyFile, PolicyFileMessage},
    policy_file_access::PolicyFileAccess,
    tailnet_membership::TailscaleMembership,
    tailnet_presses::{TailnetRowMessage, pressed_then_refreshed},
};
use crate::group_indicators::{
    node_tree::{
        BusLink, GroupState, IndicatorState, Liveness, NodeAction, NodeFeed, NodePlace,
        NodeStateMessage, NodeValue, PanelItem, PanelNode, PinState, Presence,
    },
    subscribed_snapshot::SubscribedSnapshot,
};

mod exit_lan_access;
mod exit_node_choice;
pub mod exit_node_rows;
mod exit_nodes_problem;
mod exit_offer;
pub mod inbound_access;
mod own_node;
mod policy_file;
mod policy_file_access;
mod tailnet_membership;
pub mod tailnet_presses;
mod tailnet_rows;

pub struct TailnetReadings {
    pub tailscale: SubscribedSnapshot<Tailscale>,
    pub exit_nodes: SubscribedSnapshot<TailscaleExitNodes>,
}

#[derive(Clone, Copy)]
pub struct TailnetRowInput<'input> {
    pub readings: &'input TailnetReadings,
    pub place: NodePlace,
}

pub struct TailnetGroup {
    pub readings: TailnetReadings,
    pub membership: TailscaleMembership,
    pub own_node: OwnNode,
    pub inbound_access: InboundAccess,
    pub policy_file: PolicyFile,
    pub exit_offer: ExitOffer,
    pub exit_node_rows: ExitNodeRows,
    pub state: GroupState,
}

#[derive(Debug, Clone)]
pub enum TailnetMessage {
    Tailscale(SnapshotDelivery<Tailscale>),
    ExitNodes(SnapshotDelivery<TailscaleExitNodes>),
    Membership(TailnetRowMessage),
    OwnNode(NodeStateMessage),
    InboundAccess(InboundAccessMessage),
    PolicyFile(PolicyFileMessage),
    ExitOffer(TailnetRowMessage),
    ExitNodeRows(ExitNodeRowsMessage),
    State(NodeStateMessage),
}

impl From<NodeStateMessage> for TailnetMessage {
    fn from(message: NodeStateMessage) -> Self {
        TailnetMessage::State(message)
    }
}

#[must_use]
pub fn running_presence(tailscale: &SubscribedSnapshot<Tailscale>) -> Presence {
    match NodeValue::from(tailscale).unlisted_while_missing() {
        NodeValue::Fresh(Tailscale::Running(_)) | NodeValue::Stale(Tailscale::Running(_)) => {
            Presence::Listed
        }
        NodeValue::Missing(cause) => cause.presence,
        NodeValue::Fresh(Tailscale::Stopped | Tailscale::Starting)
        | NodeValue::Stale(Tailscale::Stopped | Tailscale::Starting)
        | NodeValue::Valueless => Presence::Unlisted,
    }
}

fn refreshed_feeds() -> Task<TailnetMessage> {
    Task::batch([
        NodeFeed::snapshot_feed::<Tailscale>((), TailnetMessage::Tailscale).refresh(),
        NodeFeed::snapshot_feed::<TailscaleExitNodes>((), TailnetMessage::ExitNodes).refresh(),
    ])
}

impl TailnetGroup {
    #[must_use]
    pub fn without_policy_file() -> Self {
        Self::with_access(PolicyFileAccess::NoApiToken)
    }

    #[must_use]
    pub fn with_policy_file(token_path: PathBuf) -> Self {
        Self::with_access(PolicyFileAccess::ApiToken {
            token_path,
            policy_file: Box::default(),
        })
    }

    fn with_access(policy_file_access: PolicyFileAccess) -> Self {
        let state = GroupState::from(IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tailnet));
        let row_state = |name| IndicatorState::from(state.row_key(NodeName::fixed(name)));
        Self {
            readings: TailnetReadings {
                tailscale: SubscribedSnapshot::default(),
                exit_nodes: SubscribedSnapshot::default(),
            },
            membership: TailscaleMembership {
                state: row_state(TailscaleMembership::NAME),
            },
            own_node: OwnNode {
                state: row_state(OwnNode::NAME),
            },
            inbound_access: InboundAccess {
                inbound_access: SubscribedSnapshot::default(),
                state: row_state(InboundAccess::NAME),
            },
            policy_file: PolicyFile {
                system_bus: BusLink::Disconnected,
                access: policy_file_access,
                state: row_state(PolicyFile::NAME),
            },
            exit_offer: ExitOffer {
                state: row_state(ExitOffer::NAME),
            },
            exit_node_rows: ExitNodeRows::new(&state),
            state,
        }
    }

    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Tailnet.title())
    }

    pub(super) fn row_input(&self, place: NodePlace) -> TailnetRowInput<'_> {
        TailnetRowInput {
            readings: &self.readings,
            place,
        }
    }

    fn icon_view<'node>(&self, config: &Config) -> Element<'node, TailnetMessage> {
        IconGlyph::from(SimpleIcon::Tailscale).view(config.theme.font.icon_size_px, text_color)
    }

    fn to_rows(
        &mut self,
        message: &NodeStateMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TailnetMessage> {
        NodeAction::Batch(vec![
            self.membership
                .update(TailnetRowMessage::State(message.clone()), config, clock)
                .map(TailnetMessage::Membership),
            self.own_node
                .update(message.clone(), config, clock)
                .map(TailnetMessage::OwnNode),
            self.inbound_access
                .update(InboundAccessMessage::State(message.clone()), config, clock)
                .map(TailnetMessage::InboundAccess),
            self.policy_file
                .update(PolicyFileMessage::State(message.clone()), config, clock)
                .map(TailnetMessage::PolicyFile),
            self.exit_offer
                .update(TailnetRowMessage::State(message.clone()), config, clock)
                .map(TailnetMessage::ExitOffer),
            self.exit_node_rows
                .update(
                    ExitNodeRowsMessage::EveryRow(message.clone()),
                    config,
                    clock,
                )
                .map(TailnetMessage::ExitNodeRows),
        ])
    }
}

impl PanelNode for TailnetGroup {
    type Message = TailnetMessage;
    type Input<'input> = NodePlace;

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
    ) -> Element<'node, TailnetMessage> {
        match place {
            NodePlace::MenuHeader(layout) | NodePlace::MenuRow(layout) => MenuRow::new(
                MenuRowContent::new(self.name().to_string())
                    .icon(move |_engagement| self.icon_view(config))
                    .value(Space::new())
                    .toggles(self.state.toggles(config, MenuRowEmphasis::Plain)),
            )
            .view(layout, menu_metrics(config)),
            NodePlace::PanelItem => Row::with_children(
                (self.state.pin == PinState::Pinned)
                    .then(|| PanelItem::new(self.icon_view(config)).group_view(&self.state, config))
                    .into_iter()
                    .chain(self.placed_rows(
                        config,
                        clock,
                        NodePlace::PanelItem,
                        |state| state.effective_pin() == PinState::Pinned,
                        |_row_state, element| element,
                    )),
            )
            .align_y(Alignment::Center)
            .into(),
            NodePlace::Handle(_) => self.icon_view(config),
        }
    }

    fn update(
        &mut self,
        message: TailnetMessage,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TailnetMessage> {
        match message {
            TailnetMessage::Tailscale(delivery) => {
                self.readings.tailscale.receive(delivery, clock);
                NodeAction::None
            }
            TailnetMessage::ExitNodes(delivery) => {
                self.readings.exit_nodes.receive(delivery, clock);
                self.exit_node_rows.reconcile(&self.readings, &self.state);
                NodeAction::None
            }
            TailnetMessage::Membership(TailnetRowMessage::Press(press))
            | TailnetMessage::ExitOffer(TailnetRowMessage::Press(press))
            | TailnetMessage::ExitNodeRows(
                ExitNodeRowsMessage::Choice(_, TailnetRowMessage::Press(press))
                | ExitNodeRowsMessage::LanAccess(TailnetRowMessage::Press(press)),
            ) => pressed_then_refreshed(press, refreshed_feeds).into(),
            TailnetMessage::Membership(message) => self
                .membership
                .update(message, config, clock)
                .map(TailnetMessage::Membership),
            TailnetMessage::OwnNode(message) => self
                .own_node
                .update(message, config, clock)
                .map(TailnetMessage::OwnNode),
            TailnetMessage::InboundAccess(message) => self
                .inbound_access
                .update(message, config, clock)
                .map(TailnetMessage::InboundAccess),
            TailnetMessage::PolicyFile(message) => self
                .policy_file
                .update(message, config, clock)
                .map(TailnetMessage::PolicyFile),
            TailnetMessage::ExitOffer(message) => self
                .exit_offer
                .update(message, config, clock)
                .map(TailnetMessage::ExitOffer),
            TailnetMessage::ExitNodeRows(message) => self
                .exit_node_rows
                .update(message, config, clock)
                .map(TailnetMessage::ExitNodeRows),
            TailnetMessage::State(
                message @ (NodeStateMessage::Restore(_) | NodeStateMessage::Buses(_)),
            ) => {
                let restored = self.state.update(message.clone());
                NodeAction::Batch(vec![restored, self.to_rows(&message, config, clock)])
            }
            TailnetMessage::State(message) => {
                let changed = self.state.update(message);
                let inherit = NodeStateMessage::Inherit(self.state.setting());
                NodeAction::Batch(vec![changed, self.to_rows(&inherit, config, clock)])
            }
        }
    }

    fn subscription(&self, config: &Config) -> Subscription<TailnetMessage> {
        let readers_live = [
            self.membership.state.liveness(),
            self.own_node.state.liveness(),
            self.inbound_access.state.liveness(),
            self.policy_file.state.liveness(),
            self.exit_offer.state.liveness(),
        ]
        .into_iter()
        .chain(self.exit_node_rows.liveness())
        .any(|liveness| liveness != Liveness::Closed);
        let shared_readings = if readers_live {
            Subscription::batch([
                NodeFeed::snapshot_feed::<Tailscale>((), TailnetMessage::Tailscale).subscription(),
                NodeFeed::snapshot_feed::<TailscaleExitNodes>((), TailnetMessage::ExitNodes)
                    .subscription(),
            ])
        } else {
            Subscription::none()
        };
        Subscription::batch([
            shared_readings,
            self.inbound_access
                .subscription(config)
                .map(TailnetMessage::InboundAccess),
            self.policy_file
                .subscription(config)
                .map(TailnetMessage::PolicyFile),
        ])
    }
}
