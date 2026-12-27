use std::{
    collections::BTreeMap,
    ops::{Index, IndexMut},
};

use corredo::popovers::MenuRowLayout;
use iced::{
    Element, Subscription,
    widget::{Column, Row, Space},
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::IndicatorKey, menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, DrawPlacement, GroupNode, Liveness, NodeAction, NodeStateMessage,
    panel_node::PanelNode,
};

pub trait MenuGroup<Menu: PanelNode> {
    fn view<'node>(
        &'node self,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Menu::Message>;

    fn cascade_groups<'node>(
        &'node self,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Menu::Message>>;

    fn card<'node>(
        &'node self,
        key: &IndicatorKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer;

    fn update(
        &mut self,
        message: Menu::Message,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message>;

    fn state_changed(
        &mut self,
        message: NodeStateMessage,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message>;

    fn menu_reading_changed(
        &mut self,
        _input: Menu::ChildInput<'_>,
        _config: &Config,
        _clock: Clock,
    ) -> NodeAction<Menu::Message> {
        NodeAction::None
    }

    fn menu_reading_liveness(&self) -> Liveness {
        Liveness::Closed
    }

    fn subscription(
        &self,
        input: Menu::ChildInput<'_>,
        config: &Config,
    ) -> Subscription<Menu::Message>;
}

impl<Menu, Group> MenuGroup<Menu> for Group
where
    Menu: PanelNode,
    Menu::Message: Send + From<Group::Message>,
    Group: GroupNode<Parent = Menu>,
    Group::Message: TryFrom<Menu::Message>,
{
    fn view<'node>(
        &'node self,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Menu::Message> {
        GroupNode::view(self, input, config, clock, placement).map(Menu::Message::from)
    }

    fn cascade_groups<'node>(
        &'node self,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Menu::Message>> {
        vec![
            self.cascade_group(input, config, clock, layout, open_submenus)
                .map(Menu::Message::from),
        ]
    }

    fn card<'node>(
        &'node self,
        key: &IndicatorKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        GroupNode::card(self, key, input, config, clock)
    }

    fn update(
        &mut self,
        message: Menu::Message,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        let Ok(message) = Group::Message::try_from(message) else {
            return NodeAction::None;
        };
        GroupNode::update(self, message, input, config, clock).map(Menu::Message::from)
    }

    fn state_changed(
        &mut self,
        message: NodeStateMessage,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        GroupNode::update(self, Group::Message::from(message), input, config, clock)
            .map(Menu::Message::from)
    }

    fn menu_reading_changed(
        &mut self,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        self.parent_reading_changed(input, config, clock)
            .map(Menu::Message::from)
    }

    fn menu_reading_liveness(&self) -> Liveness {
        self.parent_reading_liveness()
    }

    fn subscription(
        &self,
        input: Menu::ChildInput<'_>,
        config: &Config,
    ) -> Subscription<Menu::Message> {
        GroupNode::subscription(self, input, config).map(Menu::Message::from)
    }
}

pub struct MenuGroups<Menu: PanelNode> {
    pub groups: BTreeMap<Menu::ChildKey, Box<dyn MenuGroup<Menu>>>,
}

impl<Menu: PanelNode> Default for MenuGroups<Menu> {
    fn default() -> Self {
        Self {
            groups: BTreeMap::new(),
        }
    }
}

impl<Menu: PanelNode> Index<Menu::ChildKey> for MenuGroups<Menu> {
    type Output = dyn MenuGroup<Menu>;

    fn index(&self, key: Menu::ChildKey) -> &Self::Output {
        self.groups[&key].as_ref()
    }
}

impl<Menu: PanelNode> IndexMut<Menu::ChildKey> for MenuGroups<Menu> {
    fn index_mut(&mut self, key: Menu::ChildKey) -> &mut Self::Output {
        self.groups
            .get_mut(&key)
            .expect("a menu inserts a group for every key it offers")
            .as_mut()
    }
}

impl<Menu: PanelNode<Message: Send>> MenuGroups<Menu> {
    #[must_use]
    pub fn group(mut self, key: Menu::ChildKey, group: impl MenuGroup<Menu> + 'static) -> Self {
        self.groups.insert(key, Box::new(group));
        self
    }

    pub fn view<'node>(
        &'node self,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Menu::Message> {
        let child_placement = match placement {
            DrawPlacement::IndicatorRow(layout) | DrawPlacement::GroupRow(layout) => {
                DrawPlacement::GroupRow(layout)
            }
            DrawPlacement::PanelItem => DrawPlacement::PanelItem,
            DrawPlacement::Handle(_) => return Space::new().into(),
        };
        let children = self
            .groups
            .values()
            .map(|group| group.view(input, config, clock, child_placement));
        match child_placement {
            DrawPlacement::PanelItem => Row::with_children(children).into(),
            DrawPlacement::IndicatorRow(_)
            | DrawPlacement::GroupRow(_)
            | DrawPlacement::Handle(_) => Column::with_children(children).into(),
        }
    }

    pub fn cascade_groups<'node>(
        &'node self,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Menu::Message>> {
        self.groups
            .values()
            .flat_map(|group| group.cascade_groups(input, config, clock, layout, open_submenus))
            .collect()
    }

    #[must_use]
    pub fn card<'node>(
        &'node self,
        key: &IndicatorKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self.groups
            .values()
            .map(|group| group.card(key, input, config, clock))
            .find(|offer| matches!(offer, CardOffer::Card(_)))
            .unwrap_or(CardOffer::NoCard)
    }

    pub fn state_changed(
        &mut self,
        message: &NodeStateMessage,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        self.groups
            .values_mut()
            .map(|group| group.state_changed(message.clone(), input, config, clock))
            .collect()
    }

    pub fn menu_reading_changed(
        &mut self,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        self.groups
            .values_mut()
            .map(|group| group.menu_reading_changed(input, config, clock))
            .collect()
    }

    #[must_use]
    pub fn menu_reading_liveness(&self) -> Liveness {
        self.groups
            .values()
            .map(|group| group.menu_reading_liveness())
            .fold(Liveness::Closed, Liveness::min)
    }

    pub fn subscription(
        &self,
        input: Menu::ChildInput<'_>,
        config: &Config,
    ) -> Subscription<Menu::Message> {
        Subscription::batch(
            self.groups
                .values()
                .map(|group| group.subscription(input, config)),
        )
    }
}
