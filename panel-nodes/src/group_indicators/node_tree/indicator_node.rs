use std::fmt::Display;

use corredo::{popovers::ControlledValue, press_actions::PressAction};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::hover_card_body::{Section, shown_hover_card::HoverCard},
};
use sottomano_toml_config::Config;

use super::{
    ChildState, IndicatorState, Liveness, NodeAction, NodeGestures, NodeStateMessage, Presence,
    panel_node::PanelNode,
};

pub enum CardOffer {
    Card(HoverCard),
    NoCard,
}

#[derive(Debug, Clone)]
pub enum ChildEvent<ChildMessage> {
    Node(ChildMessage),
    State(NodeStateMessage),
}

impl<ChildMessage> From<NodeStateMessage> for ChildEvent<ChildMessage> {
    fn from(message: NodeStateMessage) -> Self {
        ChildEvent::State(message)
    }
}

#[derive(Debug, Clone)]
pub struct KeyedChildEvent<ChildKey, ChildMessage> {
    pub key: ChildKey,
    pub event: ChildEvent<ChildMessage>,
}

pub type ParentInput<'parent, Node> =
    <<Node as IndicatorNode>::Group as PanelNode>::ChildInput<'parent>;

pub type ParentMessage<Node> = <<Node as IndicatorNode>::Group as PanelNode>::ChildMessage;

pub trait IndicatorNode: Display {
    type Group: PanelNode;

    fn presence(&self, _input: ParentInput<'_, Self>) -> Presence {
        Presence::Listed
    }

    fn icon<'node>(
        &'node self,
        input: ParentInput<'node, Self>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ParentMessage<Self>>;

    fn value<'node>(
        &'node self,
        _input: ParentInput<'node, Self>,
        _state: &IndicatorState,
        _config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, ParentMessage<Self>> {
        ControlledValue::Absent
    }

    fn pinned_view<'node>(
        &'node self,
        input: ParentInput<'node, Self>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, ParentMessage<Self>> {
        let icon = self.icon(input, state, config, clock);
        match self.value(input, state, config, clock) {
            ControlledValue::Absent => icon,
            shown => row![icon, shown.joined(config.theme.spacing.item_gap)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _input: ParentInput<'node, Self>,
        _config: &'node Config,
    ) -> NodeGestures<'node, ParentMessage<Self>> {
        NodeGestures::default()
    }

    fn sections<'node>(
        &'node self,
        _input: ParentInput<'node, Self>,
        _config: &'node Config,
        _clock: Clock,
    ) -> Vec<Section> {
        Vec::new()
    }

    fn press_actions(&self) -> Vec<PressAction> {
        Vec::new()
    }

    fn section_titles(&self) -> Vec<&'static str> {
        Vec::new()
    }

    fn update(
        &mut self,
        _message: ParentMessage<Self>,
        _input: ParentInput<'_, Self>,
        _state: &mut ChildState,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<ParentMessage<Self>>> {
        NodeAction::None
    }

    fn reading_changed(
        &mut self,
        _input: ParentInput<'_, Self>,
        _state: &mut ChildState,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<ParentMessage<Self>>> {
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: ParentInput<'_, Self>,
        _liveness: Liveness,
        _config: &Config,
    ) -> Subscription<ParentMessage<Self>> {
        Subscription::none()
    }
}
