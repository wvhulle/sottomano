use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt::Display,
    hash::Hash,
    mem::take,
    ops::Index,
};

use corredo::popovers::{MenuItem, MenuRowLayout};
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_keys::child_identity::ChildIdentity,
    menu_handles::node_key::NodeKey,
    node_paths::{IndicatorPath, PlacedChild, group_paths::GroupPath},
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, ChildEvent, ChildState, DrawPlacement, GroupFilling, GroupHeadline,
    GroupState, KeyedChildEvent, Liveness, MenuGroup, NodeAction, NodeStateMessage, NodeTarget,
    PinState, Presence,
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

    fn indicator_rows<'node, GroupKey>(
        &'node self,
        shown_keys: impl IntoIterator<Item = Self::ChildKey>,
        input: Self::ChildInput<'node>,
        group_key: &GroupKey,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
    ) -> impl Iterator<Item = MenuItem<'node, Self::Message>>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        GroupKey: Clone,
        IndicatorPath: From<PlacedChild<GroupKey, Self::ChildKey>>,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let group_key = group_key.clone();
        shown_keys
            .into_iter()
            .map(|key| (&self[key.clone()], key))
            .filter(move |(entry, _key)| entry.presence(input, clock) == Presence::Listed)
            .map(move |(entry, key)| {
                entry.menu_item(key, input, &group_key, group_state, config, clock, layout)
            })
    }

    fn group_view<'node, GroupKey>(
        &'node self,
        headline: GroupHeadline<'node, Self::Message>,
        input: Self::ChildInput<'node>,
        group_key: &GroupKey,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        GroupKey: Clone,
        GroupPath: From<GroupKey>,
        IndicatorPath: From<PlacedChild<GroupKey, Self::ChildKey>>,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let toasting_states = self.child_keys().filter_map(|key| match self[key].state() {
            ChildState::Toasting(toasting) => Some(toasting),
            ChildState::Quiet(_) => None,
        });
        let group_path = GroupPath::from(group_key.clone());
        let group_key = group_key.clone();
        let pinned_indicators = self
            .child_keys()
            .map(|key| (&self[key.clone()], key))
            .filter(move |(entry, _key)| {
                entry.presence(input, clock) == Presence::Listed
                    && entry.state().indicator().effective_pin(group_state) == PinState::Pinned
            })
            .map(move |(entry, key)| {
                entry.pinned_item(key, input, &group_key, group_state, config, clock)
            });
        headline.view(
            &group_path,
            group_state,
            toasting_states,
            pinned_indicators,
            config,
            placement,
        )
    }

    fn indicator_cascade<'node, GroupKey>(
        &'node self,
        headline: GroupHeadline<'node, Self::Message>,
        filling: GroupFilling,
        row_keys: Vec<Self::ChildKey>,
        input: Self::ChildInput<'node>,
        group_key: &GroupKey,
        group_state: &'node GroupState,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> CascadeGroup<'node, Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        GroupKey: Clone,
        GroupPath: From<GroupKey>,
        IndicatorPath: From<PlacedChild<GroupKey, Self::ChildKey>>,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let placement = DrawPlacement::GroupRow(layout);
        CascadeGroup::with_rows_when_open(
            GroupPath::from(group_key.clone()),
            filling,
            self.group_view(
                headline,
                input,
                group_key,
                group_state,
                config,
                clock,
                placement,
            ),
            open_submenus,
            || {
                self.indicator_rows(
                    row_keys,
                    input,
                    group_key,
                    group_state,
                    config,
                    clock,
                    layout,
                )
                .collect()
            },
        )
    }

    fn indicator_card<'node>(
        &'node self,
        indicator_path: &IndicatorPath,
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
        indicator_path
            .typed_child()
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
            let liveness = self[key.clone()].state().liveness(group_state);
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
            .map(|key| self[key].state().liveness(group_state))
            .fold(Liveness::Closed, Liveness::min)
    }

    fn update_indicator<GroupKey>(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        keyed: KeyedChildEvent<Self::ChildKey, Self::ChildMessage>,
        input: Self::ChildInput<'_>,
        group_key: &GroupKey,
        group_state: &GroupState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        GroupKey: Clone,
        IndicatorPath: From<PlacedChild<GroupKey, Self::ChildKey>>,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        let KeyedChildEvent { key, event } = keyed;
        let Some(node) = indicators.get_mut(&key) else {
            return NodeAction::None;
        };
        let indicator_path = IndicatorPath::placed(group_key, &key);
        match event {
            ChildEvent::Node(message) => node.update(message, input, config, clock),
            ChildEvent::State(message) => {
                node.state_mut()
                    .update(&indicator_path, message, group_state)
            }
        }
        .addressed(&indicator_path, config, clock)
        .map(move |event| {
            let key = key.clone();
            Self::Message::from(KeyedChildEvent { key, event })
        })
    }

    fn readings_changed<GroupKey>(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        reads_changed: impl Fn(&Self::ChildKey) -> bool,
        input: Self::ChildInput<'_>,
        group_key: &GroupKey,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>
    where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized + 'static,
        Self::ChildKey: Hash + ChildIdentity,
        GroupKey: Clone,
        IndicatorPath: From<PlacedChild<GroupKey, Self::ChildKey>>,
        Self::Message:
            From<NodeStateMessage> + From<KeyedChildEvent<Self::ChildKey, Self::ChildMessage>>,
    {
        indicators
            .iter_mut()
            .filter(|(key, _entry)| reads_changed(key))
            .map(|(key, node)| {
                let key = key.clone();
                let indicator_path = IndicatorPath::placed(group_key, &key);
                node.reading_changed(input, config, clock)
                    .addressed(&indicator_path, config, clock)
                    .map(move |event| {
                        let key = key.clone();
                        Self::Message::from(KeyedChildEvent { key, event })
                    })
            })
            .collect()
    }

    fn renew_indicator<GroupKey>(
        indicators: &mut BTreeMap<Self::ChildKey, Box<dyn IndicatorNode<Self>>>,
        fresh: (Self::ChildKey, Box<dyn IndicatorNode<Self>>),
        group_key: &GroupKey,
        group_state: &GroupState,
    ) where
        Self: PanelNode<Child = dyn IndicatorNode<Self>> + Sized,
        Self::ChildKey: Hash + ChildIdentity,
        GroupKey: Clone,
        IndicatorPath: From<PlacedChild<GroupKey, Self::ChildKey>>,
    {
        let (key, mut fresh_node) = fresh;
        match indicators.entry(key) {
            Entry::Occupied(mut present) => {
                *fresh_node.state_mut() = take(present.get_mut().state_mut());
                present.insert(fresh_node);
            }
            Entry::Vacant(vacant) => {
                fresh_node
                    .state_mut()
                    .restore(&IndicatorPath::placed(group_key, vacant.key()), group_state);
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
        Self::ChildKey: TryFrom<GroupPath>,
        Self::Child: MenuGroup<Self>,
    {
        let Ok(group_key) = Self::ChildKey::try_from(card_target.into()) else {
            return CardOffer::NoCard;
        };
        self.present_child(&group_key)
            .map_or(CardOffer::NoCard, |group| {
                group.card(card_target, input, config, clock)
            })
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
