use std::{
    collections::BTreeMap,
    fmt::{Display, Formatter, Result},
    ops::Index,
};

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Element, Subscription};
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::hover_card_body::Section};
use sottomano_toml_config::Config;

use super::{
    ChildEvent, ChildState, IndicatorNode, IndicatorState, Liveness, NodeAction, NodeGestures,
    Presence, panel_node::PanelNode, press_states::PressStates, section_node::SectionNode,
};

pub struct IndexedIndicator<Node, SectionKey, PressState, Group: PanelNode> {
    pub node: Node,
    pub sections: BTreeMap<SectionKey, SectionNode<Node, Group>>,
    pub press_states: PressStates<Node, PressState, Group>,
}

impl<Node: Display, SectionKey, PressState, Group: PanelNode> Display
    for IndexedIndicator<Node, SectionKey, PressState, Group>
{
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        self.node.fmt(formatter)
    }
}

impl<Node, SectionKey: Ord, PressState, Group: PanelNode> Index<SectionKey>
    for IndexedIndicator<Node, SectionKey, PressState, Group>
{
    type Output = SectionNode<Node, Group>;

    fn index(&self, key: SectionKey) -> &Self::Output {
        &self.sections[&key]
    }
}

impl<Node: Display, SectionKey: Copy + Ord, PressState, Group: PanelNode> PanelNode
    for IndexedIndicator<Node, SectionKey, PressState, Group>
{
    type ChildKey = SectionKey;
    type Child = SectionNode<Node, Group>;
    type ChildMessage = !;
    type ChildInput<'parent> = Group::ChildInput<'parent>;
    type Message = Group::ChildMessage;
}

impl<Node, SectionKey, PressState, Group> IndicatorNode<Group>
    for IndexedIndicator<Node, SectionKey, PressState, Group>
where
    Node: IndicatorNode<Group>,
    SectionKey: Copy + Ord,
    PressState: Copy + Ord,
    Group: PanelNode,
{
    fn presence(&self, input: Group::ChildInput<'_>) -> Presence {
        self.node.presence(input)
    }

    fn icon<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::ChildMessage> {
        self.node.icon(input, state, config, clock)
    }

    fn value<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, Group::ChildMessage> {
        self.node.value(input, state, config, clock)
    }

    fn pinned_view<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::ChildMessage> {
        self.node.pinned_view(input, state, config, clock)
    }

    fn update(
        &mut self,
        message: Group::ChildMessage,
        input: Group::ChildInput<'_>,
        state: &mut ChildState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<Group::ChildMessage>> {
        self.node.update(message, input, state, config, clock)
    }

    fn reading_changed(
        &mut self,
        input: Group::ChildInput<'_>,
        state: &mut ChildState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<ChildEvent<Group::ChildMessage>> {
        self.node.reading_changed(input, state, config, clock)
    }

    fn subscription(
        &self,
        input: Group::ChildInput<'_>,
        liveness: Liveness,
        config: &Config,
    ) -> Subscription<Group::ChildMessage> {
        self.node.subscription(input, liveness, config)
    }

    fn gestures<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
    ) -> NodeGestures<'node, Group::ChildMessage> {
        self.press_states.offered(&self.node, input, config)
    }

    fn sections<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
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
