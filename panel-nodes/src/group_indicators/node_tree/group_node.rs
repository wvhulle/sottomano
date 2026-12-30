use std::hash::Hash;

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, glyph_icons::icon_glyph::IconGlyph,
    indicator_keys::child_identity::ChildIdentity,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, DrawPlacement, GroupFilling, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, ListedIndicator, Liveness, NodeAction, NodeStateMessage, Presence,
    panel_node::PanelNode,
};

#[derive(Debug, Clone)]
pub struct KeyedGroupMessage<GroupKey, GroupMessage> {
    pub key: GroupKey,
    pub message: GroupMessage,
}

pub trait GroupNode:
    PanelNode<
        ChildKey: Hash + ChildIdentity,
        Child = dyn IndicatorNode<Self>,
        Message: From<NodeStateMessage>
                     + From<
            KeyedChildEvent<<Self as PanelNode>::ChildKey, <Self as PanelNode>::ChildMessage>,
        >,
    > + Sized
    + 'static
{
    type Parent: PanelNode;

    fn group_state(&self) -> &GroupState;

    #[must_use]
    fn discovered_indicators() -> Vec<ListedIndicator> {
        Vec::new()
    }

    fn presence(&self, _input: <Self::Parent as PanelNode>::ChildInput<'_>) -> Presence {
        Presence::Listed
    }

    fn child_input<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
    ) -> Self::ChildInput<'node>;

    fn row_keys(&self, _input: <Self::Parent as PanelNode>::ChildInput<'_>) -> Vec<Self::ChildKey> {
        self.child_keys().collect()
    }

    fn filling<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
        clock: Clock,
    ) -> GroupFilling {
        let child_input = self.child_input(input);
        if self
            .row_keys(input)
            .into_iter()
            .any(|key| self[key].presence(child_input, clock) == Presence::Listed)
        {
            GroupFilling::Filled
        } else {
            GroupFilling::Empty
        }
    }

    fn node_glyph(&self) -> IconGlyph;

    fn headline<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> GroupHeadline<'node, Self::Message>;

    fn headline_card<'node>(
        &'node self,
        _input: <Self::Parent as PanelNode>::ChildInput<'node>,
        _config: &'node Config,
        _clock: Clock,
    ) -> CardOffer {
        CardOffer::NoCard
    }

    fn update(
        &mut self,
        group_key: &<Self::Parent as PanelNode>::ChildKey,
        message: Self::Message,
        input: <Self::Parent as PanelNode>::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>;

    fn parent_reading_changed(
        &mut self,
        _group_key: &<Self::Parent as PanelNode>::ChildKey,
        _input: <Self::Parent as PanelNode>::ChildInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<Self::Message> {
        NodeAction::None
    }

    fn parent_reading_liveness(&self) -> Liveness {
        Liveness::Closed
    }

    fn subscription(
        &self,
        input: <Self::Parent as PanelNode>::ChildInput<'_>,
        config: &Config,
    ) -> Subscription<Self::Message>;
}
