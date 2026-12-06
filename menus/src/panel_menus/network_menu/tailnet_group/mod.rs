mod tailnet_row;
use std::path::PathBuf;

use iced::{Element, Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    hover_cards::hover_card_body::hover_card_source_delivery::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupTitle},
};
use sottomano_system_commands::network_connectivity::tailscale_cli_switches::{
    open_admin, switch_exit_offer, switch_exit_routing, switch_tailscale,
};
use sottomano_system_readings::{
    SnapshotDelivery,
    network_connectivity::{
        tailscale_exit_nodes::{ExitRoutingSwitch, TailscaleExitNodes},
        tailscale_inbound_access::TailscaleInboundAccess,
        tailscale_policy_file::TailscalePolicyFile,
        tailscale_status::{ExitOfferSwitch, Tailscale, TailscaleSwitch},
    },
    system_protocol_clients::shell_command_output,
};
use sottomano_toml_config::Config;

use self::tailnet_row::TailnetRow;
use crate::{
    group_indicators::{
        group_indicator::{GroupIndicator, IndicatorRefresh},
        indicator_group_content::{GroupEvent, IndicatorGroupHeader},
        panel_node::{
            BoxedNode, Liveness, NodeAlerts, NodeKey, NodeOpening, NodePlacement, PanelNode,
        },
        subscribed_snapshot::SubscribedSnapshot,
    },
    group_menus::group_menu_state::GroupMenuState,
    panel_menus::{
        menu_routing::PanelMenusMessage,
        network_menu::tailnet_group::tailnet_membership_indicator::{
            TAILNET_MEMBERSHIP_GLYPH, tailscale_indicator,
        },
    },
};

const TAILSCALE_EXIT_NODES_GLYPH: Phosphor = Phosphor::SignOut(Weight::Regular);

mod exit_node_choice_indicator;
mod exit_offer_indicator;
mod inbound_access_indicator;
mod own_node_indicator;
mod policy_file_access;
mod policy_file_indicator;
mod tailnet_membership_indicator;

use self::policy_file_access::PolicyFileAccess;

pub struct TailnetGroup {
    tailscale: SubscribedSnapshot<Tailscale>,
    tailscale_exit_nodes: SubscribedSnapshot<TailscaleExitNodes>,
    inbound_access: SubscribedSnapshot<TailscaleInboundAccess>,
    policy_file_access: PolicyFileAccess,
}

#[derive(Debug)]
pub enum TailnetMessage {
    Tailscale(SnapshotDelivery<Tailscale>),
    ExitNodesDelivered(SnapshotDelivery<TailscaleExitNodes>),
    InboundAccessFetched(SnapshotDelivery<TailscaleInboundAccess>),
    PolicyFileFetched(SnapshotDelivery<TailscalePolicyFile>),
}

#[derive(Debug, Clone)]
pub enum TailnetInteraction {
    SwitchTailscale(TailscaleSwitch),
    SwitchExitOffer(ExitOfferSwitch),
    SwitchExitRouting(ExitRoutingSwitch),
    OpenAdminConsole,
    Refresh,
}

fn refreshed_after_switch(
    switch_label: String,
    switch_work: impl Future<Output = Result<(), shell_command_output::Error>> + Send + 'static,
) -> Task<TailnetMessage> {
    Task::future(switch_work).then(move |switched| {
        if let Err(command_error) = switched {
            tracing::warn!("{switch_label}: {command_error}");
        }
        TailnetGroup::refresh()
    })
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
        Self {
            tailscale: SubscribedSnapshot::default(),
            tailscale_exit_nodes: SubscribedSnapshot::default(),
            inbound_access: SubscribedSnapshot::default(),
            policy_file_access,
        }
    }

    fn headline_sources() -> Subscription<PanelMenusMessage> {
        Subscription::batch([
            snapshot_subscription::<Tailscale>(()).map(TailnetMessage::Tailscale),
            snapshot_subscription::<TailscaleExitNodes>(()).map(TailnetMessage::ExitNodesDelivered),
        ])
        .map(PanelMenusMessage::from)
    }

    fn refresh() -> Task<TailnetMessage> {
        Task::batch([
            first_delivery::<Tailscale>(()).map(TailnetMessage::Tailscale),
            first_delivery::<TailscaleExitNodes>(()).map(TailnetMessage::ExitNodesDelivered),
        ])
    }

    pub fn update(&mut self, message: TailnetMessage, clock: Clock) -> Task<TailnetMessage> {
        match message {
            TailnetMessage::Tailscale(delivery) => self.tailscale.receive(delivery, clock),
            TailnetMessage::ExitNodesDelivered(delivery) => {
                self.tailscale_exit_nodes.receive(delivery, clock);
            }
            TailnetMessage::InboundAccessFetched(delivery) => {
                self.inbound_access.receive(delivery, clock);
            }
            TailnetMessage::PolicyFileFetched(delivery) => {
                self.policy_file_access.receive(delivery, clock);
            }
        }
        Task::none()
    }

    pub fn interact(&mut self, interaction: TailnetInteraction) -> Task<TailnetMessage> {
        match interaction {
            TailnetInteraction::SwitchTailscale(tailscale_switch) => refreshed_after_switch(
                format!("tailscale {tailscale_switch:?}"),
                switch_tailscale(tailscale_switch),
            ),
            TailnetInteraction::SwitchExitOffer(exit_offer_switch) => refreshed_after_switch(
                format!("tailscale exit offer {exit_offer_switch:?}"),
                switch_exit_offer(exit_offer_switch),
            ),
            TailnetInteraction::SwitchExitRouting(exit_routing_switch) => refreshed_after_switch(
                format!("tailscale exit routing {exit_routing_switch:?}"),
                switch_exit_routing(exit_routing_switch),
            ),
            TailnetInteraction::OpenAdminConsole => {
                use sottomano_system_readings::blocking_background_work::blocking;
                Task::future(blocking("tailscale admin", || {
                    if let Err(open_failure) = open_admin() {
                        tracing::warn!("tailscale admin console: {open_failure}");
                    }
                }))
                .discard()
            }
            TailnetInteraction::Refresh => Self::refresh(),
        }
    }

    fn running_tailnet_indicators<'view>(
        &'view self,
        tailscale: &'view Tailscale,
    ) -> Vec<GroupIndicator<'view>> {
        let Tailscale::Running(tailnet) = tailscale else {
            return Vec::new();
        };
        let policy_file_indicators = match self.policy_file_access {
            PolicyFileAccess::ApiToken { .. } => vec![self.policy_file_row()],
            PolicyFileAccess::NoApiToken => Vec::new(),
        };
        [self.inbound_access_row()]
            .into_iter()
            .chain(policy_file_indicators)
            .chain([self.exit_offer_row(tailnet)])
            .collect()
    }

    #[must_use]
    fn tailnet_rows(&self, clock: Clock) -> Vec<GroupIndicator<'_>> {
        let tailscale_listing = move || {
            self.tailscale.indicator_rows(
                |held_snapshot| {
                    let membership_indicator = tailscale_indicator(held_snapshot, clock);
                    let membership_indicators = self
                        .membership_switch_indicator(membership_indicator, held_snapshot)
                        .when_shown();
                    let own_node_indicators = self.own_node_rows(held_snapshot);
                    membership_indicators
                        .into_iter()
                        .chain(own_node_indicators)
                        .chain(self.running_tailnet_indicators(held_snapshot))
                        .collect()
                },
                TAILNET_MEMBERSHIP_GLYPH.into(),
            )
        };
        let exit_node_listing = move || match self.tailscale_exit_nodes.failure() {
            Some(failure_indicator) => self
                .exit_node_choice_indicators()
                .into_iter()
                .chain(vec![
                    failure_indicator
                        .indicator(TAILSCALE_EXIT_NODES_GLYPH.into())
                        .with_hover_card(Box::new(move |_| {
                            self.tailscale_exit_nodes
                                .sections_described_by(|_| Vec::new())
                        })),
                ])
                .collect(),
            None => self.exit_node_choice_indicators(),
        };
        [tailscale_listing(), exit_node_listing()]
            .into_iter()
            .flatten()
            .map(|tailnet_indicator| tailnet_indicator.refreshed_by(TailnetInteraction::Refresh))
            .collect()
    }
}

#[derive(Clone, Copy)]
pub struct TailnetGroupNode<'model> {
    pub tailnet: &'model TailnetGroup,
    pub config: &'model Config,
    pub node_states: &'model GroupMenuState,
}

impl<'model> TailnetGroupNode<'model> {
    #[must_use]
    pub fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tailnet)
    }

    #[must_use]
    pub fn title(&self) -> IndicatorGroupTitle {
        IndicatorGroupTitle::fixed(IndicatorGroupFamily::Tailnet.title())
    }

    fn header(&self, _clock: Clock) -> IndicatorGroupHeader<'model> {
        IndicatorGroupHeader::sole(
            IndicatorGroupFamily::Tailnet,
            GroupIndicator::glyph_only(
                IndicatorGroupFamily::Tailnet.title(),
                SimpleIcon::Tailscale.into(),
            ),
        )
    }
}

impl<'model> PanelNode<'model> for TailnetGroupNode<'model> {
    fn key(&self) -> NodeKey {
        NodeKey::Group(self.identity())
    }

    fn liveness(&self) -> Liveness {
        self.node_states.liveness(&self.key())
    }

    fn source(&self) -> Subscription<PanelMenusMessage> {
        TailnetGroup::headline_sources()
    }

    fn alerts(&self, clock: Clock) -> NodeAlerts {
        self.header(clock).node_alerts()
    }

    fn children(&self, clock: Clock) -> Vec<BoxedNode<'model>> {
        let group = *self;
        let tailnet = self.tailnet;
        let headline_card_sources = match self.node_states.hovered_headline(&self.identity()) {
            NodeOpening::Opened => self.header(clock).headline_indicator.section_nodes(
                &self.key(),
                Liveness::Pinned,
                self.config,
                clock,
            ),
            NodeOpening::Closed => Vec::new(),
        };
        tailnet
            .tailnet_rows(clock)
            .into_iter()
            .map(|indicator| Box::new(TailnetRow { group, indicator }) as BoxedNode<'model>)
            .chain(headline_card_sources)
            .collect()
    }

    fn hover_card(&self, clock: Clock) -> Option<HoverCard> {
        self.header(clock).node_hover_card(self.node_states, clock)
    }

    fn refresh(&self, clock: Clock) -> IndicatorRefresh {
        self.header(clock).headline_indicator.refresh
    }

    fn view(
        self: Box<Self>,
        placement: NodePlacement,
        clock: Clock,
    ) -> Element<'model, GroupEvent> {
        let group = *self;
        group.header(clock).node_view(
            move || group.children(clock),
            group.config,
            group.node_states,
            placement,
            clock,
        )
    }
}
