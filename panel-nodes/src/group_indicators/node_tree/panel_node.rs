use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt::Display,
    hash::Hash,
    iter::once,
    mem::take,
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::IndicatorKey,
    indicator_keys::erased_child_key::ChildIdentity, menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, ChildEvent, ChildState, DrawPlacement, GroupHeadline, GroupState,
    KeyedChildEvent, Liveness, MenuGroup, NodeAction, NodeStateMessage, NodeTarget, PinState,
    Presence,
};
use crate::group_indicators::node_tree::IndicatorNode;

pub trait PanelNode:
    Display + Index<<Self as PanelNode>::ChildKey, Output = <Self as PanelNode>::Child>
{
    type ChildKey: Clone + Ord + Send + Sync + 'static;
    type Child: ?Sized;
    type ChildMessage: Clone + Send + 'static;
    type ChildInput<'parent>: Copy;
    type Message: Clone + Send + 'static;

    fn child_keys(&self) -> impl Iterator<Item = Self::ChildKey>;

    fn present_child(&self, key: &Self::ChildKey) -> Option<&Self::Child> {
        self.child_keys()
            .any(|present| present == *key)
            .then(|| &self[key.clone()])
    }

    fn indicator_rows<'node>(
        &'node self,
        shown_keys: impl IntoIterator<Item = Self::ChildKey>,
        input: Self::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> impl Iterator<Item = MenuItem<'node, Self::Message>>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        shown_keys
            .into_iter()
            .map(|key| (&self[key.clone()], key))
            .filter(move |(entry, _key)| entry.presence(input, clock) == Presence::Listed)
            .map(move |(entry, key)| {
                entry.menu_item(key, input, group_state, config, clock, layout)
            })
    }

    fn group_view<'node>(
        &'node self,
        headline: GroupHeadline<'node, Self::Message>,
        input: Self::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let toasting_states = self.child_keys().filter_map(|key| match self[key].state() {
            ChildState::Toasting(toasting) => Some(toasting),
            ChildState::Quiet(_) => None,
        });
        let pinned_indicators = self
            .child_keys()
            .map(|key| (&self[key.clone()], key))
            .filter(move |(entry, _key)| {
                entry.presence(input, clock) == Presence::Listed
                    && entry.state().indicator().effective_pin(group_state) == PinState::Pinned
            })
            .map(move |(entry, key)| entry.pinned_item(key, input, group_state, config, clock));
        headline.view(
            group_state,
            toasting_states,
            pinned_indicators,
            config,
            placement,
        )
    }

    fn indicator_cascade<'node>(
        &'node self,
        headline: GroupHeadline<'node, Self::Message>,
        row_keys: Vec<Self::ChildKey>,
        input: Self::ChildInput<'node>,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> CascadeGroup<'node, Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let placement = DrawPlacement::GroupRow(layout);
        CascadeGroup::with_rows_when_open(
            group_state.key.clone(),
            self.group_view(headline, input, group_state, config, clock, placement),
            open_submenus,
            || {
                self.indicator_rows(row_keys, input, group_state, config, clock, layout)
                    .collect()
            },
        )
    }

    fn indicator_card<'node>(
        &'node self,
        indicator_key: &IndicatorKey,
        input: Self::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        indicator_key
            .child
            .typed()
            .and_then(|child_key| self.present_child(child_key))
            .map_or(CardOffer::NoCard, |indicator| {
                indicator.hover_card(input, config, clock)
            })
    }

    fn indicator_subscriptions(
        &self,
        input: Self::ChildInput<'_>,
        group_state: &GroupState,
        config: &Config,
    ) -> Subscription<Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        Subscription::batch(self.child_keys().map(|key| {
            let liveness = self[key.clone()]
                .state()
                .liveness(&group_state.indicator_key(&key), group_state);
            self[key.clone()]
                .subscription(input, liveness, config)
                .with(key)
                .map(|(key, message)| {
                    let event = ChildEvent::Node(message);
                    Self::Message::from(KeyedChildEvent { key, event })
                })
        }))
    }

    fn liveness_among(
        &self,
        keys: impl IntoIterator<Item = Self::ChildKey>,
        group_state: &GroupState,
    ) -> Liveness
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized,
        Self::ChildKey: Hash + ChildIdentity,
    {
        keys.into_iter()
            .map(|key| {
                let indicator_key = group_state.indicator_key(&key);
                self[key].state().liveness(&indicator_key, group_state)
            })
            .fold(Liveness::Closed, Liveness::min)
    }

    fn update_indicator(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        keyed: KeyedChildEvent<Self::ChildKey, Self::ChildMessage>,
        input: Self::ChildInput<'_>,
        group_state: &GroupState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let KeyedChildEvent { key, event } = keyed;
        let Some(node) = indicators.get_mut(&key) else {
            return NodeAction::None;
        };
        let indicator_key = group_state.indicator_key(&key);
        match event {
            ChildEvent::Node(message) => node.update(message, input, config, clock),
            ChildEvent::State(message) => {
                node.state_mut()
                    .update(&indicator_key, message, group_state)
            }
        }
        .addressed(&indicator_key, config, clock)
        .map(move |event| {
            let key = key.clone();
            Self::Message::from(KeyedChildEvent { key, event })
        })
    }

    fn indicator_state_changed(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        key: Self::ChildKey,
        message: NodeStateMessage,
        group_state: &GroupState,
    ) -> NodeAction<Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message: From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let Some(node) = indicators.get_mut(&key) else {
            return NodeAction::None;
        };
        let indicator_key = group_state.indicator_key(&key);
        let state_change = node
            .state_mut()
            .update(&indicator_key, message, group_state);
        state_change.map(move |event| {
            KeyedChildEvent {
                key: key.clone(),
                event,
            }
            .into()
        })
    }

    fn group_state_changed(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        message: NodeStateMessage,
        group_state: &mut GroupState,
    ) -> NodeAction<Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let for_children = match &message {
            NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_) => {
                message.clone()
            }
            _ => NodeStateMessage::GroupChanged,
        };
        let group_changed = group_state.update(message);
        let children_changed = indicators.iter_mut().map(|(key, node)| {
            let indicator_key = group_state.indicator_key(key);
            node.state_mut()
                .update(&indicator_key, for_children.clone(), group_state)
        });
        once(group_changed).chain(children_changed).collect()
    }

    fn readings_changed(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        reads_changed: impl Fn(&Self::ChildKey) -> bool,
        input: Self::ChildInput<'_>,
        group_state: &GroupState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        indicators
            .iter_mut()
            .filter(|(key, _entry)| reads_changed(key))
            .map(|(key, node)| {
                let key = key.clone();
                let indicator_key = group_state.indicator_key(&key);
                node.reading_changed(input, config, clock)
                    .addressed(&indicator_key, config, clock)
                    .map(move |event| {
                        let key = key.clone();
                        Self::Message::from(KeyedChildEvent { key, event })
                    })
            })
            .collect()
    }

    fn renew_indicator(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        fresh: (Self::ChildKey, Box<dyn IndicatorNode<Self>>),
        group_state: &GroupState,
    ) where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized,
        Self::ChildKey: Hash + ChildIdentity,
    {
        let (key, mut fresh_node) = fresh;
        match indicators.entry(key) {
            Entry::Occupied(mut present) => {
                *fresh_node.state_mut() = take(present.get_mut().state_mut());
                present.insert(fresh_node);
            }
            Entry::Vacant(vacant) => {
                let indicator_key = group_state.indicator_key(vacant.key());
                fresh_node
                    .state_mut()
                    .restore(&indicator_key, &group_state.restored);
                vacant.insert(fresh_node);
            }
        }
    }

    fn group_views<'node>(
        &'node self,
        input: Self::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> impl Iterator<Item = Element<'node, Self::Message>>
    where
        Self: Sized,
        Self::Child: MenuGroup<Self>,
    {
        self.child_keys()
            .filter(move |key| self[key.clone()].presence(input) == Presence::Listed)
            .map(move |key| self[key.clone()].view(key, input, config, clock, placement))
    }

    fn group_cascades<'node>(
        &'node self,
        input: Self::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Self::Message>>
    where
        Self: Sized,
        Self::Child: MenuGroup<Self>,
    {
        self.child_keys()
            .filter(move |key| self[key.clone()].presence(input) == Presence::Listed)
            .map(|key| {
                self[key.clone()].cascade_group(key, input, config, clock, layout, open_submenus)
            })
            .collect()
    }

    fn group_card<'node>(
        &'node self,
        card_target: &NodeTarget,
        input: Self::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer
    where
        Self: Sized,
        Self::Child: MenuGroup<Self>,
    {
        self.child_keys()
            .map(|key| self[key].card(card_target, input, config, clock))
            .find(|offer| matches!(offer, CardOffer::Card(_)))
            .unwrap_or(CardOffer::NoCard)
    }

    fn group_subscriptions(
        &self,
        input: Self::ChildInput<'_>,
        config: &Config,
    ) -> Subscription<Self::Message>
    where
        Self: Sized,
        Self::Child: MenuGroup<Self>,
    {
        Subscription::batch(
            self.child_keys()
                .map(|key| self[key.clone()].subscription(key, input, config)),
        )
    }
}
