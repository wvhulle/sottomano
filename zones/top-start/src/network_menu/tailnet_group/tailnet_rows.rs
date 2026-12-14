use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_panel_nodes::group_indicators::node_tree::{
    CardedNode, DrawPlacement, IndicatorState, PanelNode, Presence,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::shown_hover_card::HoverCard,
    indicator_group_identity::{IndicatorGroupFamily, NodeName},
};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetMessage};
use crate::network_menu::tailnet_group::running_presence;

impl TailnetGroup {
    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: DrawPlacement,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, TailnetMessage>) -> Placed,
    ) -> Vec<Placed> {
        let tailscale = &self.tailscale;
        let membership_row = shown(&self.membership.state).then(|| {
            placed(
                &self.membership.state,
                self.membership
                    .view(config, clock, place, tailscale, &self.state)
                    .map(TailnetMessage::Membership),
            )
        });
        let own_node_row = (running_presence(tailscale) == Presence::Listed
            && shown(&self.own_node.state))
        .then(|| {
            placed(
                &self.own_node.state,
                self.own_node
                    .view(config, clock, place, tailscale, &self.state)
                    .map(TailnetMessage::OwnNode),
            )
        });
        let inbound_access_row = (self.inbound_access.presence(tailscale) == Presence::Listed
            && shown(&self.inbound_access.state))
        .then(|| {
            placed(
                &self.inbound_access.state,
                self.inbound_access
                    .view(config, clock, place, tailscale, &self.state)
                    .map(TailnetMessage::InboundAccess),
            )
        });
        let policy_file_row = (self.policy_file.presence(tailscale) == Presence::Listed
            && shown(&self.policy_file.state))
        .then(|| {
            placed(
                &self.policy_file.state,
                self.policy_file
                    .view(config, clock, place, tailscale, &self.state)
                    .map(TailnetMessage::PolicyFile),
            )
        });
        let exit_offer_row = (running_presence(tailscale) == Presence::Listed
            && shown(&self.exit_offer.state))
        .then(|| {
            placed(
                &self.exit_offer.state,
                self.exit_offer
                    .view(config, clock, place, tailscale, &self.state)
                    .map(TailnetMessage::ExitOffer),
            )
        });
        membership_row
            .into_iter()
            .chain(own_node_row)
            .chain(inbound_access_row)
            .chain(policy_file_row)
            .chain(exit_offer_row)
            .chain(self.exit_node_rows.placed_rows(
                config,
                clock,
                &self.exit_nodes,
                place,
                |row_state, element| placed(row_state, element.map(TailnetMessage::ExitNodeRows)),
                &self.state,
            ))
            .collect()
    }

    #[must_use]
    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, TailnetMessage>> {
        self.placed_rows(
            config,
            clock,
            DrawPlacement::MenuRow(layout),
            |_| true,
            |row_state: &IndicatorState, element| row_state.menu_item(element, &self.state),
        )
    }
}

impl TailnetGroup {
    #[must_use]
    pub fn name(&self) -> NodeName {
        NodeName::fixed(IndicatorGroupFamily::Tailnet.title())
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> Option<HoverCard> {
        let tailscale = &self.tailscale;
        match row {
            name if *name == self.membership.name() => {
                Some(
                    self.membership
                        .hover_card(config, clock, tailscale, &self.state),
                )
            }
            name if *name == self.own_node.name() => {
                Some(
                    self.own_node
                        .hover_card(config, clock, tailscale, &self.state),
                )
            }
            name if *name == self.inbound_access.name() => {
                Some(
                    self.inbound_access
                        .hover_card(config, clock, tailscale, &self.state),
                )
            }
            name if *name == self.policy_file.name() => {
                Some(
                    self.policy_file
                        .hover_card(config, clock, tailscale, &self.state),
                )
            }
            name if *name == self.exit_offer.name() => {
                Some(
                    self.exit_offer
                        .hover_card(config, clock, tailscale, &self.state),
                )
            }
            name => self
                .exit_node_rows
                .card(config, name, &self.exit_nodes, clock, &self.state),
        }
    }
}
