use std::{collections::BTreeMap, hash::Hash, iter::once};

use sottomano_surfaces::{
    indicator_keys::child_identity::ChildIdentity,
    node_paths::{IndicatorPath, PlacedChild, group_paths::GroupPath},
};

use super::{
    GroupState, IndicatorNode, KeyedChildEvent, NodeAction, NodeStateChange, NodeStateMessage,
    NodeTarget, RowFocus, panel_node::PanelNode,
};

pub fn indicator_state_changed<Group, GroupKey>(
    indicators: &mut BTreeMap<Group::ChildKey, Box<dyn IndicatorNode<Group>>>,
    key: Group::ChildKey,
    message: NodeStateMessage,
    group_key: &GroupKey,
    group_state: &GroupState,
) -> NodeAction<Group::Message>
where
    Group: PanelNode<Child = dyn IndicatorNode<Group>> + 'static,
    Group::ChildKey: Hash + ChildIdentity,
    GroupKey: Clone,
    IndicatorPath: From<PlacedChild<GroupKey, Group::ChildKey>>,
    Group::Message: From<KeyedChildEvent<Group::ChildKey, Group::ChildMessage>>,
{
    let Some(node) = indicators.get_mut(&key) else {
        return NodeAction::None;
    };
    let indicator_path = IndicatorPath::placed(group_key, &key);
    let state_change = node
        .state_mut()
        .update(&indicator_path, message, group_state);
    state_change.map(move |event| {
        KeyedChildEvent {
            key: key.clone(),
            event,
        }
        .into()
    })
}

pub fn group_state_changed<Group, GroupKey>(
    indicators: &mut BTreeMap<Group::ChildKey, Box<dyn IndicatorNode<Group>>>,
    message: NodeStateMessage,
    group_key: &GroupKey,
    group_state: &mut GroupState,
) -> NodeAction<Group::Message>
where
    Group: PanelNode<Child = dyn IndicatorNode<Group>> + 'static,
    Group::ChildKey: Hash + ChildIdentity,
    GroupKey: Clone,
    GroupPath: From<GroupKey>,
    IndicatorPath: From<PlacedChild<GroupKey, Group::ChildKey>>,
    Group::Message:
        From<NodeStateMessage> + From<KeyedChildEvent<Group::ChildKey, Group::ChildMessage>>,
{
    let group_path = GroupPath::from(group_key.clone());
    match message {
        NodeStateMessage::Addressed(NodeTarget::Group(_), change) => group_state_changed(
            indicators,
            NodeStateMessage::Change(change),
            group_key,
            group_state,
        ),
        NodeStateMessage::Addressed(NodeTarget::Row(indicator_path), change) => {
            let Some(child_key) = indicator_path.typed_child::<Group::ChildKey>() else {
                return NodeAction::None;
            };
            indicator_state_changed(
                indicators,
                child_key.clone(),
                NodeStateMessage::Change(change),
                group_key,
                group_state,
            )
        }
        NodeStateMessage::Focus(focus) => {
            let focused_row: Option<Group::ChildKey> = focus
                .focused_row_in(&group_path)
                .and_then(IndicatorPath::typed_child)
                .cloned();
            indicators.iter_mut().for_each(|(key, node)| {
                node.state_mut().indicator_mut().focus = if focused_row.as_ref() == Some(key) {
                    RowFocus::Focused
                } else {
                    RowFocus::Elsewhere
                };
            });
            group_state.update(&group_path, NodeStateMessage::Focus(focus))
        }
        NodeStateMessage::Restore(_) => {
            let group_restored = group_state.update(&group_path, message);
            let rows_restored = indicators.iter_mut().map(|(key, node)| {
                let indicator_path = IndicatorPath::placed(group_key, key);
                node.state_mut().restore(&indicator_path, group_state);
                node.state().announced_watch(&indicator_path, group_state)
            });
            once(group_restored).chain(rows_restored).collect()
        }
        NodeStateMessage::Change(NodeStateChange::SetWatch(_)) => {
            let group_watch_set = group_state.update(&group_path, message);
            let rows_followed = indicators.iter_mut().map(|(key, node)| {
                let indicator_path = IndicatorPath::placed(group_key, key);
                node.state_mut().update(
                    &indicator_path,
                    NodeStateMessage::GroupWatchSet,
                    group_state,
                )
            });
            once(group_watch_set).chain(rows_followed).collect()
        }
        message => group_state.update(&group_path, message),
    }
}
