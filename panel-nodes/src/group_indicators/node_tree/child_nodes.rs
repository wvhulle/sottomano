use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt::Display,
    hash::Hash,
    iter::once,
    ops::{Index, IndexMut},
};

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::NodeName,
};
use sottomano_toml_config::Config;

use super::{
    ChildEvent, ChildState, GroupState, IndicatorNode, IndicatorState, KeyedChildEvent, Liveness,
    NodeAction, NodeStateMessage, RestoredStates, ToastingState, WatchSetting,
    panel_node::PanelNode,
};

pub struct ChildEntry<Group: PanelNode> {
    pub state: ChildState,
    pub node: Box<dyn IndicatorNode<Group>>,
}

pub struct ChildNodes<Group: PanelNode> {
    pub entries: BTreeMap<Group::ChildKey, ChildEntry<Group>>,
    pub stored: RestoredStates,
}

impl<Group: PanelNode> Default for ChildNodes<Group> {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            stored: RestoredStates::Unrestored,
        }
    }
}

impl<Group: PanelNode> Index<Group::ChildKey> for ChildNodes<Group> {
    type Output = ChildEntry<Group>;

    fn index(&self, key: Group::ChildKey) -> &Self::Output {
        &self.entries[&key]
    }
}

impl<Group: PanelNode> IndexMut<Group::ChildKey> for ChildNodes<Group> {
    fn index_mut(&mut self, key: Group::ChildKey) -> &mut Self::Output {
        self.entries
            .get_mut(&key)
            .expect("a parent inserts a child for every key it offers")
    }
}

impl<Group> ChildNodes<Group>
where
    Group: PanelNode + 'static,
    Group::ChildKey: Hash + Display + Send + Sync + 'static,
    Group::ChildMessage: Clone + Send,
    Group::Message: Clone
        + Send
        + From<NodeStateMessage>
        + From<KeyedChildEvent<Group::ChildKey, Group::ChildMessage>>,
{
    #[must_use]
    pub fn quiet(
        mut self,
        group_state: &GroupState,
        key: Group::ChildKey,
        node: impl IndicatorNode<Group> + 'static,
    ) -> Self {
        let state = ChildState::Quiet(fresh_state(group_state, &key));
        self.entries.insert(
            key,
            ChildEntry {
                state,
                node: Box::new(node),
            },
        );
        self
    }

    #[must_use]
    pub fn toasting(
        mut self,
        group_state: &GroupState,
        key: Group::ChildKey,
        default_watch: AlertWatch,
        node: impl IndicatorNode<Group> + 'static,
    ) -> Self {
        let state = ChildState::Toasting(ToastingState {
            indicator: fresh_state(group_state, &key),
            watch: WatchSetting::Unset,
            default_watch,
        });
        self.entries.insert(
            key,
            ChildEntry {
                state,
                node: Box::new(node),
            },
        );
        self
    }

    pub fn renew_quiet(
        &mut self,
        group_state: &GroupState,
        key: Group::ChildKey,
        node: impl IndicatorNode<Group> + 'static,
    ) {
        let node = Box::new(node);
        match self.entries.entry(key) {
            Entry::Occupied(mut present) => present.get_mut().node = node,
            Entry::Vacant(vacant) => {
                let mut state = fresh_state(group_state, vacant.key());
                self.stored.prepare(&mut state);
                vacant.insert(ChildEntry {
                    state: ChildState::Quiet(state),
                    node,
                });
            }
        }
    }

    pub fn renew_toasting(
        &mut self,
        group_state: &GroupState,
        key: Group::ChildKey,
        default_watch: AlertWatch,
        node: impl IndicatorNode<Group> + 'static,
    ) {
        let node = Box::new(node);
        match self.entries.entry(key) {
            Entry::Occupied(mut present) => present.get_mut().node = node,
            Entry::Vacant(vacant) => {
                let mut state = ToastingState {
                    indicator: fresh_state(group_state, vacant.key()),
                    watch: WatchSetting::Unset,
                    default_watch,
                };
                self.stored.prepare_toasting(&mut state);
                vacant.insert(ChildEntry {
                    state: ChildState::Toasting(state),
                    node,
                });
            }
        }
    }

    pub fn replace_quiet(
        &mut self,
        group_state: &GroupState,
        nodes: BTreeMap<Group::ChildKey, impl IndicatorNode<Group> + 'static>,
    ) {
        self.entries.retain(|key, _entry| nodes.contains_key(key));
        nodes
            .into_iter()
            .for_each(|(key, node)| self.renew_quiet(group_state, key, node));
    }

    pub fn update(
        &mut self,
        key: Group::ChildKey,
        event: ChildEvent<Group::ChildMessage>,
        input: Group::ChildInput<'_>,
        group_state: &GroupState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Group::Message> {
        let Some(ChildEntry { state, node }) = self.entries.get_mut(&key) else {
            return NodeAction::None;
        };
        match event {
            ChildEvent::Node(message) => node.update(message, input, state, config, clock),
            ChildEvent::State(message) => state.update(message, group_state),
        }
        .map(move |event| {
            Group::Message::from(KeyedChildEvent {
                key: key.clone(),
                event,
            })
        })
    }

    pub fn child_state_changed(
        &mut self,
        key: Group::ChildKey,
        message: NodeStateMessage,
        group_state: &GroupState,
    ) -> NodeAction<Group::Message> {
        let Some(entry) = self.entries.get_mut(&key) else {
            return NodeAction::None;
        };
        entry.state.update(message, group_state).map(move |event| {
            Group::Message::from(KeyedChildEvent {
                key: key.clone(),
                event,
            })
        })
    }

    pub fn state_changed(
        &mut self,
        message: NodeStateMessage,
        group_state: &mut GroupState,
    ) -> NodeAction<Group::Message> {
        self.stored.update(&message);
        let for_children = match &message {
            NodeStateMessage::Restore(_) | NodeStateMessage::BusConnectionChanged(_) => {
                message.clone()
            }
            _ => NodeStateMessage::GroupChanged,
        };
        let group_changed = group_state.update(message);
        once(group_changed)
            .chain(
                self.entries
                    .values_mut()
                    .map(|entry| entry.state.update(for_children.clone(), group_state)),
            )
            .collect()
    }

    pub fn reading_changed(
        &mut self,
        key: Group::ChildKey,
        input: Group::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Group::Message> {
        let ChildEntry { state, node } = &mut self[key.clone()];
        node.reading_changed(input, state, config, clock)
            .map(move |event| {
                Group::Message::from(KeyedChildEvent {
                    key: key.clone(),
                    event,
                })
            })
    }

    pub fn all_readings_changed(
        &mut self,
        input: Group::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Group::Message> {
        self.entries
            .iter_mut()
            .map(|(key, ChildEntry { state, node })| {
                let key = key.clone();
                node.reading_changed(input, state, config, clock)
                    .map(move |event| {
                        Group::Message::from(KeyedChildEvent {
                            key: key.clone(),
                            event,
                        })
                    })
            })
            .collect()
    }

    pub fn subscription(
        &self,
        input: Group::ChildInput<'_>,
        group_state: &GroupState,
        config: &Config,
    ) -> Subscription<Group::Message> {
        Subscription::batch(self.entries.iter().map(|(key, entry)| {
            entry
                .node
                .subscription(input, entry.state.liveness(group_state), config)
                .with(key.clone())
                .map(|(key, message)| {
                    Group::Message::from(KeyedChildEvent {
                        key,
                        event: ChildEvent::Node(message),
                    })
                })
        }))
    }

    pub fn liveness_among(
        &self,
        keys: impl IntoIterator<Item = Group::ChildKey>,
        group_state: &GroupState,
    ) -> Liveness {
        keys.into_iter()
            .map(|key| self[key].state.liveness(group_state))
            .find(|liveness| *liveness != Liveness::Closed)
            .unwrap_or(Liveness::Closed)
    }

    #[must_use]
    pub fn widest_liveness(&self, group_state: &GroupState) -> Liveness {
        self.entries
            .values()
            .map(|entry| entry.state.liveness(group_state))
            .fold(group_state.liveness(), Liveness::min)
    }

    pub fn toasting_states(&self) -> impl Iterator<Item = &ToastingState> {
        self.entries
            .values()
            .filter_map(|entry| match &entry.state {
                ChildState::Toasting(toasting) => Some(toasting),
                ChildState::Quiet(_) => None,
            })
    }
}

fn fresh_state(group_state: &GroupState, key: &impl Display) -> IndicatorState {
    IndicatorState::from(group_state.row_key(&NodeName::Named(key.to_string().into())))
}
