use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt::Display,
    hash::Hash,
    iter::once,
    mem::take,
    ops::{Index, IndexMut},
};

use iced::Subscription;
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::hover_card_body::shown_hover_card::AlertWatch,
};
use sottomano_toml_config::Config;

use super::{
    ChildEvent, ChildState, GroupState, IndicatorNode, IndicatorState, KeyedChildEvent, Liveness,
    NodeAction, NodeOpening, NodeStateMessage, RestoredStates, ToastingState, WatchSetting,
    panel_node::PanelNode,
};

pub struct ChildNodes<Group: PanelNode> {
    pub entries: BTreeMap<Group::ChildKey, Box<dyn IndicatorNode<Group>>>,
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
    type Output = dyn IndicatorNode<Group>;

    fn index(&self, key: Group::ChildKey) -> &Self::Output {
        self.entries[&key].as_ref()
    }
}

impl<Group: PanelNode> IndexMut<Group::ChildKey> for ChildNodes<Group> {
    fn index_mut(&mut self, key: Group::ChildKey) -> &mut Self::Output {
        self.entries
            .get_mut(&key)
            .expect("a parent inserts a child for every key it offers")
            .as_mut()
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
        _group_state: &GroupState,
        key: Group::ChildKey,
        node: impl IndicatorNode<Group> + 'static,
    ) -> Self {
        self.entries.insert(key, Box::new(node));
        self
    }

    #[must_use]
    pub fn toasting(
        mut self,
        _group_state: &GroupState,
        key: Group::ChildKey,
        default_watch: AlertWatch,
        mut node: impl IndicatorNode<Group> + 'static,
    ) -> Self {
        *node.state_mut() = ChildState::Toasting(ToastingState {
            indicator: IndicatorState::default(),
            watch: WatchSetting::Unset,
            default_watch,
        });
        self.entries.insert(key, Box::new(node));
        self
    }

    pub fn renew_quiet(
        &mut self,
        group_state: &GroupState,
        key: Group::ChildKey,
        node: impl IndicatorNode<Group> + 'static,
    ) {
        let mut node: Box<dyn IndicatorNode<Group>> = Box::new(node);
        match self.entries.entry(key) {
            Entry::Occupied(mut present) => {
                *node.state_mut() = take(present.get_mut().state_mut());
                present.insert(node);
            }
            Entry::Vacant(vacant) => {
                let indicator_key = group_state.indicator_key(vacant.key());
                node.state_mut().restore(&indicator_key, &self.stored);
                vacant.insert(node);
            }
        }
    }

    pub fn renew_toasting(
        &mut self,
        group_state: &GroupState,
        key: Group::ChildKey,
        default_watch: AlertWatch,
        mut node: impl IndicatorNode<Group> + 'static,
    ) {
        *node.state_mut() = ChildState::Toasting(ToastingState {
            indicator: IndicatorState::default(),
            watch: WatchSetting::Unset,
            default_watch,
        });
        self.renew_quiet(group_state, key, node);
    }

    pub fn replace_quiet(
        &mut self,
        group_state: &GroupState,
        nodes: BTreeMap<Group::ChildKey, impl IndicatorNode<Group> + 'static>,
    ) {
        self.entries.retain(|key, _node| nodes.contains_key(key));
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
        let Some(node) = self.entries.get_mut(&key) else {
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
        let Some(node) = self.entries.get_mut(&key) else {
            return NodeAction::None;
        };
        let indicator_key = group_state.indicator_key(&key);
        node.state_mut()
            .update(&indicator_key, message, group_state)
            .map(move |event| {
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
            .chain(self.entries.iter_mut().map(|(key, node)| {
                let indicator_key = group_state.indicator_key(key);
                node.state_mut()
                    .update(&indicator_key, for_children.clone(), group_state)
            }))
            .collect()
    }

    pub fn reading_changed(
        &mut self,
        key: Group::ChildKey,
        input: Group::ChildInput<'_>,
        group_state: &GroupState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Group::Message> {
        let indicator_key = group_state.indicator_key(&key);
        self[key.clone()]
            .reading_changed(input, config, clock)
            .addressed(&indicator_key, config, clock)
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
        group_state: &GroupState,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Group::Message> {
        self.entries
            .iter_mut()
            .map(|(key, node)| {
                let key = key.clone();
                let indicator_key = group_state.indicator_key(&key);
                node.reading_changed(input, config, clock)
                    .addressed(&indicator_key, config, clock)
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
        Subscription::batch(self.entries.iter().map(|(key, node)| {
            let liveness = node
                .state()
                .liveness(&group_state.indicator_key(key), group_state);
            node.subscription(input, liveness, config)
                .with(key.clone())
                .map(|(key, message)| {
                    Group::Message::from(KeyedChildEvent {
                        key,
                        event: ChildEvent::Node(message),
                    })
                })
        }))
    }

    pub fn liveness(&self, key: Group::ChildKey, group_state: &GroupState) -> Liveness {
        let indicator_key = group_state.indicator_key(&key);
        self[key].state().liveness(&indicator_key, group_state)
    }

    pub fn opening(&self, key: Group::ChildKey, group_state: &GroupState) -> NodeOpening {
        let indicator_key = group_state.indicator_key(&key);
        self[key]
            .state()
            .indicator()
            .opening(&indicator_key, group_state)
    }

    pub fn liveness_among(
        &self,
        keys: impl IntoIterator<Item = Group::ChildKey>,
        group_state: &GroupState,
    ) -> Liveness {
        keys.into_iter()
            .map(|key| self.liveness(key, group_state))
            .find(|liveness| *liveness != Liveness::Closed)
            .unwrap_or(Liveness::Closed)
    }

    #[must_use]
    pub fn widest_liveness(&self, group_state: &GroupState) -> Liveness {
        self.entries
            .keys()
            .map(|key| self.liveness(key.clone(), group_state))
            .fold(group_state.liveness(), Liveness::min)
    }

    pub fn toasting_states(&self) -> impl Iterator<Item = &ToastingState> {
        self.entries.values().filter_map(|node| match node.state() {
            ChildState::Toasting(toasting) => Some(toasting),
            ChildState::Quiet(_) => None,
        })
    }
}
