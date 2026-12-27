use std::{
    collections::BTreeMap,
    convert::Infallible,
    fmt::{Display, Formatter, Result},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, Subscription};
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::hover_card_body::Section};
use sottomano_toml_config::Config;

use super::{
    ChildEvent, ChildState, IndicatorNode, IndicatorState, Liveness, NodeAction, NodeGestures,
    Presence,
    indicator_node::{ParentInput, ParentMessage},
    panel_node::PanelNode,
    press_states::PressStates,
    section_node::SectionNode,
};

pub struct IndexedIndicator<Node: IndicatorNode, SectionKey, PressState> {
    pub node: Node,
    pub sections: BTreeMap<SectionKey, SectionNode<Node>>,
    pub press_states: PressStates<Node, PressState>,
}

impl<Node: IndicatorNode, SectionKey, PressState> Display
    for IndexedIndicator<Node, SectionKey, PressState>
{
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        self.node.fmt(formatter)
    }
}

impl<Node: IndicatorNode, SectionKey: Ord, PressState> Index<SectionKey>
    for IndexedIndicator<Node, SectionKey, PressState>
{
    type Output = SectionNode<Node>;

    fn index(&self, key: SectionKey) -> &Self::Output {
        &self.sections[&key]
    }
}

impl<Node: IndicatorNode, SectionKey: Copy + Ord, PressState> PanelNode
    for IndexedIndicator<Node, SectionKey, PressState>
{
    type ChildKey = SectionKey;
    type Child = SectionNode<Node>;
    type ChildMessage = Infallible;
    type ChildInput<'parent> = ParentInput<'parent, Node>;
    type Message = ParentMessage<Node>;
}

impl<Node, SectionKey, PressState> IndicatorNode for IndexedIndicator<Node, SectionKey, PressState>
where
    Node: IndicatorNode,
    SectionKey: Copy + Ord,
    PressState: Copy + Ord,
{
    type Group = Node::Group;

    fn presence(&self, input: ParentInput<'_, Node>) -> Presence {
        self.node.presence(input)
    }

    fn icon<'node>(
        &'node self,
        input: ParentInput<'node, Node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ParentMessage<Node>> {
        self.node.icon(input, state, config, clock)
    }

    fn value<'node>(
        &'node self,
        input: ParentInput<'node, Node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, ParentMessage<Node>> {
        self.node.value(input, state, config, clock)
    }

    fn pinned_view<'node>(
        &'node self,
        input: ParentInput<'node, Node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ParentMessage<Node>> {
        self.node.pinned_view(input, state, config, clock)
    }

    fn update(
        &mut self,
        message: ParentMessage<Node>,
        input: ParentInput<'_, Node>,
        state: &mut ChildState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ParentMessage<Node>>> {
        self.node.update(message, input, state, config, clock)
    }

    fn reading_changed(
        &mut self,
        input: ParentInput<'_, Node>,
        state: &mut ChildState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<ParentMessage<Node>>> {
        self.node.reading_changed(input, state, config, clock)
    }

    fn subscription(
        &self,
        input: ParentInput<'_, Node>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<ParentMessage<Node>> {
        self.node.subscription(input, liveness, config)
    }

    fn gestures<'node>(
        &'node self,
        input: ParentInput<'node, Node>,
        config: &'node Config,
    ) -> NodeGestures<'node, ParentMessage<Node>> {
        self.press_states.offered(&self.node, input, config)
    }

    fn sections<'node>(
        &'node self,
        input: ParentInput<'node, Node>,
        config: &'node Config,
        clock: Clock,
    ) -> Vec<Section> {
        self.sections
            .values()
            .filter(|section| (section.presence)(&self.node, input) == Presence::Listed)
            .map(|section| (section.draw)(&self.node, input, config, clock).titled(section.title))
            .collect()
    }

    fn press_actions(&self) -> Vec<PressAction> {
        self.press_states.press_actions()
    }

    fn section_titles(&self) -> Vec<&'static str> {
        self.sections
            .values()
            .map(|section| section.title)
            .collect()
    }
}
