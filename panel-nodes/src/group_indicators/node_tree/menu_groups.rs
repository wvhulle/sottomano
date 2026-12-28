use std::{fmt::Display, hash::Hash};

use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::IndicatorKey, menu_handles::node_key::NodeKey,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, DrawPlacement, GroupNode, KeyedGroupMessage, Liveness, NodeAction,
    NodeStateMessage, Presence, panel_node::PanelNode,
};

pub trait MenuGroup<Menu: PanelNode>: Display {
    fn presence(&self) -> Presence;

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
        indicator_key: &IndicatorKey,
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
{
    fn presence(&self) -> Presence {
        GroupNode::presence(self)
    }

    fn view<'node>(
        &'node self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        placement: DrawPlacement,
    ) -> Element<'node, Menu::Message> {
        let headline = self.headline(input, config, clock);
        let child_input = self.child_input(input);
        self.group_view(
            headline,
            child_input,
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
        let headline = self.headline(input, config, clock);
        let child_input = self.child_input(input);
        let group_state = self.group_state();
        self.indicator_cascade(
            headline,
            child_input,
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
        indicator_key: &IndicatorKey,
        input: Menu::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        let group_key = &self.group_state().key;
        if indicator_key.group != *group_key {
            CardOffer::NoCard
        } else if indicator_key.name == group_key.family.title() {
            self.headline_card(input, config, clock)
        } else {
            self.indicator_card(indicator_key, self.child_input(input), config, clock)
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
        GroupNode::update(self, message, input, config, clock)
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
        GroupNode::update(self, Group::Message::from(message), input, config, clock).map(keyed::<
            Menu,
            Group::Message,
        >(
            key
        ))
    }

    fn menu_reading_changed(
        &mut self,
        key: Menu::ChildKey,
        input: Menu::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Menu::Message> {
        self.parent_reading_changed(input, config, clock)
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
