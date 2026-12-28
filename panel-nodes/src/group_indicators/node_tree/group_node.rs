use std::{fmt::Display, hash::Hash};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::IndicatorKey, indicator_group_key::NodeName,
    menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, ChildNodes, DrawPlacement, GroupHeadline, GroupState, IndicatorNode,
    KeyedChildEvent, Liveness, NodeAction, NodeStateMessage, panel_node::PanelNode,
};

pub trait GroupNode:
    PanelNode<
        ChildKey: Hash + Display + Send + Sync + 'static,
        Child = dyn IndicatorNode<Self>,
        ChildMessage: Clone + Send,
        Message: Clone
                     + Send
                     + From<NodeStateMessage>
                     + From<
            KeyedChildEvent<<Self as PanelNode>::ChildKey, <Self as PanelNode>::ChildMessage>,
        >,
    > + Sized
    + 'static
{
    type Parent: PanelNode;

    fn children(&self) -> &ChildNodes<Self>;

    fn group_state(&self) -> &GroupState;

    fn child_input<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
    ) -> Self::ChildInput<'node>;

    fn headline<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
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
        message: Self::Message,
        input: <Self::Parent as PanelNode>::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>;

    fn parent_reading_changed(
        &mut self,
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

    fn view<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Self::Message> {
        self.children().group_view(
            self.headline(input, config, clock),
            self.child_input(input),
            self.group_state(),
            config,
            clock,
            placement,
        )
    }

    fn rows_view<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> Vec<MenuItem<'node, Self::Message>> {
        self.children().menu_rows(
            self.child_input(input),
            self.group_state(),
            config,
            clock,
            layout,
        )
    }

    fn cascade_group<'node>(
        &'node self,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> CascadeGroup<'node, Self::Message> {
        CascadeGroup::with_rows_when_open(
            self.group_state().key.clone(),
            self.view(input, config, clock, DrawPlacement::GroupRow(layout)),
            open_submenus,
            || self.rows_view(input, config, clock, layout),
        )
    }

    fn card<'node>(
        &'node self,
        key: &IndicatorKey,
        input: <Self::Parent as PanelNode>::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        let group_key = &self.group_state().key;
        if key.group != *group_key {
            CardOffer::NoCard
        } else if key.name == group_key.family.title() {
            self.headline_card(input, config, clock)
        } else {
            self.children().named_card(
                &NodeName::Named(key.name.clone()),
                self.child_input(input),
                config,
                clock,
            )
        }
    }
}
