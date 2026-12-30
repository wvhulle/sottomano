use std::{collections::BTreeMap, fmt::Display, hash::Hash};

use corredo::{popovers::ControlledValue, press_actions::PressAction, theming::text_color};
use iced::{Alignment, Element, Subscription, widget::row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    glyph_icons::icon_glyph::IconGlyph,
    hover_cards::hover_card_body::shown_hover_card::{AlertWatch, HoverCard},
    indicator_keys::child_identity::ChildIdentity,
    node_paths::{IndicatorPath, PlacedChild},
};
use sottomano_toml_config::Config;

use super::{
    ChildState, GroupState, IndicatorState, Liveness, NodeAction, NodeGestures, NodeStateMessage,
    Presence, ToastingState, WatchSetting, panel_node::PanelNode, section_node::IndexedSections,
};

pub enum CardOffer {
    Card(HoverCard),
    NoCard,
}

impl From<CardOffer> for Option<HoverCard> {
    fn from(offer: CardOffer) -> Self {
        match offer {
            CardOffer::Card(hover_card) => Some(hover_card),
            CardOffer::NoCard => None,
        }
    }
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

pub trait IndicatorNode<Group: PanelNode>: Display + IndexedSections<Group> {
    fn state(&self) -> &ChildState;

    fn state_mut(&mut self) -> &mut ChildState;

    fn presence(&self, _input: Group::ChildInput<'_>, _clock: Clock) -> Presence {
        Presence::Listed
    }

    fn node_glyph(&self) -> IconGlyph;

    fn icon<'node>(
        &'node self,
        _input: Group::ChildInput<'node>,
        config: &'node Config,
        _clock: Clock,
    ) -> Element<'node, Group::ChildMessage> {
        self.node_glyph()
            .view(config.theme.font.icon_size_px, text_color)
    }

    fn value<'node>(
        &'node self,
        _input: Group::ChildInput<'node>,
        _config: &'node Config,
        _clock: Clock,
    ) -> ControlledValue<'node, Group::ChildMessage> {
        ControlledValue::Absent
    }

    fn pinned_view<'node>(
        &'node self,
        input: Group::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Group::ChildMessage> {
        let icon = self.icon(input, config, clock);
        match self.value(input, config, clock) {
            ControlledValue::Absent => icon,
            shown => row![icon, shown.joined(config.theme.spacing.item_gap)]
                .spacing(config.theme.spacing.item_gap)
                .align_y(Alignment::Center)
                .into(),
        }
    }

    fn gestures<'node>(
        &'node self,
        _input: Group::ChildInput<'node>,
        _config: &'node Config,
    ) -> NodeGestures<'node, Group::ChildMessage> {
        NodeGestures::default()
    }

    fn press_actions(&self) -> Vec<PressAction> {
        Vec::new()
    }

    fn update(
        &mut self,
        _message: Group::ChildMessage,
        _input: Group::ChildInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<ChildEvent<Group::ChildMessage>> {
        NodeAction::None
    }

    fn reading_changed(
        &mut self,
        _input: Group::ChildInput<'_>,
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

pub fn toasting_indicator<Group: PanelNode>(
    default_watch: AlertWatch,
    mut node: impl IndicatorNode<Group> + 'static,
) -> Box<dyn IndicatorNode<Group>> {
    *node.state_mut() = ChildState::Toasting(ToastingState {
        indicator: IndicatorState::default(),
        watch: WatchSetting::Unset,
        default_watch,
    });
    Box::new(node)
}

pub fn replace_indicators<Group, Node, GroupKey>(
    indicators: &mut BTreeMap<Group::ChildKey, Box<dyn IndicatorNode<Group>>>,
    fresh_nodes: BTreeMap<Group::ChildKey, Node>,
    group_key: &GroupKey,
    group_state: &GroupState,
) where
    Group: PanelNode<Child = dyn IndicatorNode<Group>> + 'static,
    Group::ChildKey: Hash + ChildIdentity,
    Node: IndicatorNode<Group> + 'static,
    GroupKey: Clone,
    IndicatorPath: From<PlacedChild<GroupKey, Group::ChildKey>>,
{
    indicators.retain(|key, _node| fresh_nodes.contains_key(key));
    fresh_nodes.into_iter().for_each(|(key, node)| {
        Group::renew_indicator(indicators, (key, Box::new(node)), group_key, group_state);
    });
}
