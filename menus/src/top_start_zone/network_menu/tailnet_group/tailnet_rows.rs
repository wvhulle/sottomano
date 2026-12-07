use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::Element;
use sottomano_surfaces::{background_runtime::clock::Clock, indicator_group_identity::NodeName};
use sottomano_toml_config::Config;

use super::{TailnetGroup, TailnetMessage};
use crate::group_indicators::node_tree::{
    IndicatorState, NodeCard, NodePlace, PanelNode, Presence,
};

impl TailnetGroup {
    pub(super) fn placed_rows<'node, Placed>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        place: NodePlace,
        shown: impl Fn(&IndicatorState) -> bool,
        placed: impl Fn(&IndicatorState, Element<'node, TailnetMessage>) -> Placed,
    ) -> Vec<Placed> {
        let readings = &self.readings;
        let input = self.row_input(place);
        let membership_row = shown(&self.membership.state).then(|| {
            placed(
                &self.membership.state,
                self.membership
                    .view(config, clock, input)
                    .map(TailnetMessage::Membership),
            )
        });
        let own_node_row = (self.own_node.presence(readings) == Presence::Listed
            && shown(&self.own_node.state))
        .then(|| {
            placed(
                &self.own_node.state,
                self.own_node
                    .view(config, clock, input)
                    .map(TailnetMessage::OwnNode),
            )
        });
        let inbound_access_row = (self.inbound_access.presence(readings) == Presence::Listed
            && shown(&self.inbound_access.state))
        .then(|| {
            placed(
                &self.inbound_access.state,
                self.inbound_access
                    .view(config, clock, input)
                    .map(TailnetMessage::InboundAccess),
            )
        });
        let policy_file_row = (self.policy_file.presence(readings) == Presence::Listed
            && shown(&self.policy_file.state))
        .then(|| {
            placed(
                &self.policy_file.state,
                self.policy_file
                    .view(config, clock, input)
                    .map(TailnetMessage::PolicyFile),
            )
        });
        let exit_offer_row = (self.exit_offer.presence(readings) == Presence::Listed
            && shown(&self.exit_offer.state))
        .then(|| {
            placed(
                &self.exit_offer.state,
                self.exit_offer
                    .view(config, clock, input)
                    .map(TailnetMessage::ExitOffer),
            )
        });
        membership_row
            .into_iter()
            .chain(own_node_row)
            .chain(inbound_access_row)
            .chain(policy_file_row)
            .chain(exit_offer_row)
            .chain(
                self.exit_node_rows
                    .placed_rows(config, clock, input, |row_state, element| {
                        placed(row_state, element.map(TailnetMessage::ExitNodeRows))
                    }),
            )
            .collect()
    }

    pub fn rows_view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, TailnetMessage>> {
        self.placed_rows(
            config,
            clock,
            NodePlace::MenuRow(layout),
            |_| true,
            IndicatorState::menu_item,
        )
    }

    #[must_use]
    pub fn card(&self, config: &Config, clock: Clock, row: &NodeName) -> NodeCard {
        let readings = &self.readings;
        let input = self.row_input(NodePlace::PanelItem);
        match row {
            name if *name == self.membership.name() => NodeCard::described(
                self.membership.sections(readings, clock),
                &self.membership.gestures(config, input),
            ),
            name if *name == self.own_node.name() => NodeCard::described(
                self.own_node.sections(readings),
                &self.own_node.gestures(config, input),
            ),
            name if *name == self.inbound_access.name() => NodeCard::described(
                self.inbound_access.sections(),
                &self.inbound_access.gestures(config, input),
            ),
            name if *name == self.policy_file.name() => NodeCard::described(
                self.policy_file.sections(),
                &self.policy_file.gestures(config, input),
            ),
            name if *name == self.exit_offer.name() => NodeCard::described(
                self.exit_offer.sections(readings),
                &self.exit_offer.gestures(config, input),
            ),
            name => self.exit_node_rows.card(config, name, readings),
        }
    }
}
