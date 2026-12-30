use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt::Display,
    hash::Hash,
};

use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupInstance},
    menu_handles::node_key::NodeKey,
    node_paths::{IndicatorPath, PlacedChild, group_paths::GroupPath},
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, DrawPlacement, GroupNode, KeyedGroupMessage, ListedGroup,
    ListedIndicator, Liveness, NodeAction, NodeStateMessage, NodeTarget, Presence, RestoredStates,
    panel_node::PanelNode,
};

pub trait MenuGroup<Menu: PanelNode>: Display {
    fn listed(&self, key: Menu::ChildKey) -> ListedGroup;

    fn presence(&self, input: Menu::ChildInput<'_>) -> Presence;

    fn view<'node>(
        &'node self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Menu::Message>;

    fn cascade_group<'node>(
        &'node self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> CascadeGroup<'node, Menu::Message>;

    fn card<'node>(
        &'node self,
        card_target: &NodeTarget,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer;

    fn update(
        &mut self,
        key: Menu::ChildKey,
        message: Menu::Message,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message>;

    fn state_changed(
        &mut self,
        key: Menu::ChildKey,
        message: NodeStateMessage,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message>;

    fn menu_reading_changed(
        &mut self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message>;

    fn menu_reading_liveness(&self) -> Liveness;

    fn subscription(
        &self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'_>,
        config: &Config,
    ) -> Subscription<Menu::Message>;
}

fn keyed<Menu: PanelNode, GroupMessage>(
    key: Menu::ChildKey,
) -> impl Fn(GroupMessage) -> Menu::Message + Clone
where
    Menu::Message: From<KeyedGroupMessage<Menu::ChildKey, GroupMessage>>,
{
    move |message| {
        let key = key.clone();
        Menu::Message::from(KeyedGroupMessage { key, message })
    }
}

impl<Menu, Group> MenuGroup<Menu> for Group
where
    Menu: PanelNode<ChildKey: Hash> + 'static,
    Menu::Message: From<KeyedGroupMessage<Menu::ChildKey, Group::Message>>,
    Group: GroupNode<Parent = Menu>,
    Group::Message: TryFrom<Menu::Message>,
    GroupPath: From<Menu::ChildKey>,
    IndicatorPath: From<PlacedChild<Menu::ChildKey, Group::ChildKey>>,
{
    fn listed(&self, key: Menu::ChildKey) -> ListedGroup {
        let group_path = GroupPath::from(key);
        let family = IndicatorGroupFamily::from(&group_path);
        ListedGroup {
            family,
            glyph: self.node_glyph(),
            title: match IndicatorGroupInstance::from(&group_path) {
                IndicatorGroupInstance::Sole => family.title().to_owned(),
                IndicatorGroupInstance::Durable(_) => self.to_string(),
            },
            indicators: self
                .child_keys()
                .map(|key| ListedIndicator::from(&self[key]))
                .chain(Group::discovered_indicators())
                .collect(),
        }
    }

    fn presence(&self, input: Menu::ChildInput<'_>) -> Presence {
        GroupNode::presence(self, input)
    }

    fn view<'node>(
        &'node self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Menu::Message> {
        let headline = self.headline(input, config, clock, placement);
        let child_input = self.child_input(input);
        self.group_view(
            headline,
            child_input,
            &key,
            self.group_state(),
            config,
            clock,
            placement,
        )
        .map(keyed::<Menu, Group::Message>(key))
    }

    fn cascade_group<'node>(
        &'node self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> CascadeGroup<'node, Menu::Message> {
        let headline = self.headline(input, config, clock, DrawPlacement::GroupRow(layout));
        let child_input = self.child_input(input);
        let group_state = self.group_state();
        self.indicator_cascade(
            headline,
            self.filling(input, clock),
            self.row_keys(input),
            child_input,
            &key,
            group_state,
            config,
            clock,
            layout,
            open_submenus,
        )
        .map(keyed::<Menu, Group::Message>(key))
    }

    fn card<'node>(
        &'node self,
        card_target: &NodeTarget,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        match card_target {
            NodeTarget::Group(_) => self.headline_card(input, config, clock),
            NodeTarget::Row(indicator_path) => {
                self.indicator_card(indicator_path, self.child_input(input), config, clock)
            }
        }
    }

    fn update(
        &mut self,
        key: Menu::ChildKey,
        message: Menu::Message,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        let Ok(message) = Group::Message::try_from(message) else {
            return NodeAction::None;
        };
        GroupNode::update(self, &key, message, input, config, clock)
            .map(keyed::<Menu, Group::Message>(key))
    }

    fn state_changed(
        &mut self,
        key: Menu::ChildKey,
        message: NodeStateMessage,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        GroupNode::update(
            self,
            &key,
            Group::Message::from(message),
            input,
            config,
            clock,
        )
        .map(keyed::<Menu, Group::Message>(key))
    }

    fn menu_reading_changed(
        &mut self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        self.parent_reading_changed(&key, input, config, clock)
            .map(keyed::<Menu, Group::Message>(key))
    }

    fn menu_reading_liveness(&self) -> Liveness {
        self.parent_reading_liveness()
    }

    fn subscription(
        &self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'_>,
        config: &Config,
    ) -> Subscription<Menu::Message> {
        GroupNode::subscription(self, input, config)
            .with(key)
            .map(|(key, message)| Menu::Message::from(KeyedGroupMessage { key, message }))
    }
}

pub fn settle_discovered_groups<Menu, Creator>(
    groups: &mut BTreeMap<Menu::ChildKey, Box<dyn MenuGroup<Menu>>>,
    in_family: impl Fn(&Menu::ChildKey) -> bool,
    discovered: impl IntoIterator<Item = (Menu::ChildKey, Creator)>,
) -> Vec<Menu::ChildKey>
where
    Menu: PanelNode,
    Creator: FnOnce() -> Box<dyn MenuGroup<Menu>>,
{
    let discovered: BTreeMap<Menu::ChildKey, Creator> = discovered.into_iter().collect();
    groups.retain(|key, _group| !in_family(key) || discovered.contains_key(key));
    discovered
        .into_iter()
        .filter_map(|(key, create)| match groups.entry(key.clone()) {
            Entry::Occupied(_) => None,
            Entry::Vacant(vacant) => {
                vacant.insert(create());
                Some(key)
            }
        })
        .collect()
}

pub fn renew_groups<Menu: PanelNode>(
    groups: &mut BTreeMap<Menu::ChildKey, Box<dyn MenuGroup<Menu>>>,
    in_family: impl Fn(&Menu::ChildKey) -> bool,
    fresh_keys: &[Menu::ChildKey],
    stored: &RestoredStates,
    input: Menu::ChildInput<'_>,
    config: &Config,
    clock: Clock,
) -> NodeAction<Menu::Message> {
    groups
        .iter_mut()
        .filter(|(key, _group)| in_family(key))
        .map(|(key, group)| {
            let renewed = group.menu_reading_changed(key.clone(), input, config, clock);
            let restored = match stored {
                RestoredStates::Restored(stored) if fresh_keys.contains(key) => group
                    .state_changed(
                        key.clone(),
                        NodeStateMessage::Restore(stored.clone()),
                        input,
                        config,
                        clock,
                    ),
                RestoredStates::Restored(_) | RestoredStates::Unrestored => NodeAction::None,
            };
            NodeAction::Batch(vec![renewed, restored])
        })
        .collect()
}

pub fn change_groups<Menu: PanelNode>(
    groups: &mut BTreeMap<Menu::ChildKey, Box<dyn MenuGroup<Menu>>>,
    change: impl Fn(Menu::ChildKey, &mut dyn MenuGroup<Menu>) -> NodeAction<Menu::Message>,
) -> NodeAction<Menu::Message> {
    groups
        .iter_mut()
        .map(|(key, group)| change(key.clone(), group.as_mut()))
        .collect()
}

pub fn share_state_change<Menu>(
    groups: &mut BTreeMap<Menu::ChildKey, Box<dyn MenuGroup<Menu>>>,
    message: &NodeStateMessage,
    input: Menu::ChildInput<'_>,
    config: &Config,
    clock: Clock,
) -> NodeAction<Menu::Message>
where
    Menu: PanelNode<ChildKey: TryFrom<GroupPath>>,
{
    let NodeStateMessage::Addressed(target, _) = message else {
        return change_groups(groups, |key, group| {
            group.state_changed(key, message.clone(), input, config, clock)
        });
    };
    let Ok(group_key) = Menu::ChildKey::try_from(target.into()) else {
        return NodeAction::None;
    };
    match groups.get_mut(&group_key) {
        Some(group) => group.state_changed(group_key, message.clone(), input, config, clock),
        None => NodeAction::None,
    }
}
