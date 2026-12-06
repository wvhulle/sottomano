use std::path::PathBuf;

use iced::{Subscription, Task};
use sottomano_surfaces::{
    background_runtime::{
        background_work::{first_delivery, snapshot_subscription},
        clock::Clock,
    },
    glyph_icons::{
        phosphor::{Phosphor, Weight},
        simple_icons::SimpleIcon,
    },
    indicator_group_identity::{IndicatorGroupFamily, IndicatorGroupIdentity, NodeName},
    shell_theme::status_look::StatusLook,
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

use self::tailnet_membership::TailscaleMembership;
use crate::{
    group_indicators::{
        glyph_headline::GlyphHeadline,
        indicator_drawing::NodeIcon,
        panel_node::{ErasedIndicator, ErasedNode, IndicatorGroup, PanelNode},
        subscribed_snapshot::SubscribedSnapshot,
    },
    panel_menus::network_menu::tailnet_group::{
        exit_node_choice::exit_node_nodes, exit_offer::ExitOffer, inbound_access::InboundAccess,
        own_node::OwnNode, policy_file::PolicyFile,
    },
};

const TAILSCALE_EXIT_NODES_GLYPH: Phosphor = Phosphor::SignOut(Weight::Regular);

mod exit_node_choice;
mod exit_offer;
mod inbound_access;
mod own_node;
mod policy_file;
mod policy_file_access;
mod tailnet_membership;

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
}

impl<'model> PanelNode<'model> for &'model TailnetGroup {
    type Message = TailnetMessage;
    type Interaction = TailnetInteraction;
    type Child = ErasedNode<'model>;

    fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Tailnet.title())
    }

    fn icon(&self, _config: &Config) -> NodeIcon {
        NodeIcon::Glyph(SimpleIcon::Tailscale.into())
    }

    fn source(&self, _config: &Config) -> Subscription<TailnetMessage> {
        Subscription::batch([
            snapshot_subscription::<Tailscale>(()).map(TailnetMessage::Tailscale),
            snapshot_subscription::<TailscaleExitNodes>(()).map(TailnetMessage::ExitNodesDelivered),
        ])
    }

    fn children(&self, _config: &'model Config, _clock: Clock) -> Vec<ErasedNode<'model>> {
        let tailnet_group = *self;
        [
            ErasedIndicator(TailscaleMembership { tailnet_group }).into(),
            ErasedIndicator(OwnNode { tailnet_group }).into(),
            ErasedIndicator(InboundAccess { tailnet_group }).into(),
            ErasedIndicator(PolicyFile { tailnet_group }).into(),
            ErasedIndicator(ExitOffer { tailnet_group }).into(),
        ]
        .into_iter()
        .chain(exit_node_nodes(tailnet_group))
        .collect()
    }
}

impl<'model> IndicatorGroup<'model> for &'model TailnetGroup {
    type Headline = ErasedIndicator<GlyphHeadline>;

    fn identity(&self) -> IndicatorGroupIdentity {
        IndicatorGroupIdentity::sole(IndicatorGroupFamily::Tailnet)
    }

    fn headline(&self) -> ErasedIndicator<GlyphHeadline> {
        ErasedIndicator(GlyphHeadline {
            name: NodeName::fixed(IndicatorGroupFamily::Tailnet.title()),
            status: StatusLook::default(),
        })
    }
}
