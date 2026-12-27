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

pub trait IndicatorNode<Group: PanelNode>: Display {
    fn presence(&self, _input: Group::ChildInput<'_>) -> Presence {
        Presence::Listed
    }

    fn icon<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::ChildMessage>;

    fn value<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> ControlledValue<'node, Group::ChildMessage>;

    fn pinned_view<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        state: &IndicatorState,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::ChildMessage> {
        row![
            self.icon(input, state, config, clock),
            self.value(input, state, config, clock)
                .joined(config.theme.spacing.item_gap)
        ]
        .spacing(config.theme.spacing.item_gap)
        .align_y(Alignment::Center)
        .into()
    }

    fn gestures<'node>(
        &'node self,
        _input: Group::ChildInput<'node>,
        _config: &'node Config,
    ) -> NodeGestures<'node, Group::ChildMessage> {
        NodeGestures::default()
    }

    fn sections<'node>(
        &'node self,
        _input: Group::ChildInput<'node>,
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
        _message: Group::ChildMessage,
        _input: Group::ChildInput<'_>,
        _state: &mut ChildState,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<Group::ChildMessage>> {
        NodeAction::None
    }

    fn reading_changed(
        &mut self,
        _input: Group::ChildInput<'_>,
        _state: &mut ChildState,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<Group::ChildMessage>> {
        NodeAction::None
    }

    fn subscription(
        &self,
        _input: Group::ChildInput<'_>,
        _liveness: Liveness,
        _config: &Config,
    ) -> Subscription<Group::ChildMessage> {
        Subscription::none()
    }
}
