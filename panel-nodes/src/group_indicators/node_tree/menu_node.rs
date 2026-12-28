use corredo::popovers::MenuRowLayout;
use iced::{Alignment, Element, Subscription, widget::Row};
use sottomano_surfaces::{
    background_runtime::clock::Clock, menu_handles::node_key::NodeKey,
    node_paths::group_paths::GroupPath,
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, DrawPlacement, ListedGroup, MenuGroup, NodeAction, NodeTarget,
    Presence, panel_node::PanelNode,
};
use crate::group_menus::group_menu_view::MenuHandleLook;

pub trait MenuNode:
    PanelNode<ChildKey: TryFrom<GroupPath>, Child: MenuGroup<Self>> + Sized + 'static
{
    type Zone: PanelNode;

    #[must_use]
    fn discovered_groups() -> Vec<ListedGroup> {
        Vec::new()
    }

    fn presence(&self) -> Presence {
        Presence::Listed
    }

    fn handle_look(&self, _input: <Self::Zone as PanelNode>::ChildInput<'_>) -> MenuHandleLook {
        MenuHandleLook::default()
    }

    fn child_input<'node>(
        &'node self,
        input: <Self::Zone as PanelNode>::ChildInput<'node>,
        config: &'node Config,
    ) -> Self::ChildInput<'node>;

    fn menu_cascades<'node>(
        &'node self,
        input: <Self::Zone as PanelNode>::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Self::Message>> {
        self.group_cascades(
            self.child_input(input, config),
            config,
            clock,
            layout,
            open_submenus,
        )
    }

    fn update(
        &mut self,
        message: Self::Message,
        input: <Self::Zone as PanelNode>::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message>;

    fn subscription<'node>(
        &'node self,
        input: <Self::Zone as PanelNode>::ChildInput<'node>,
        config: &'node Config,
    ) -> Subscription<Self::Message> {
        self.group_subscriptions(self.child_input(input, config), config)
    }
}

pub trait ZoneMenu<Zone: PanelNode> {
    fn listed_groups(&self) -> Vec<ListedGroup>;

    fn presence(&self) -> Presence;

    fn handle_look(&self, input: Zone::ChildInput<'_>) -> MenuHandleLook;

    fn view<'node>(
        &'node self,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Zone::Message>;

    fn cascade_groups<'node>(
        &'node self,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Zone::Message>>;

    fn card<'node>(
        &'node self,
        card_target: &NodeTarget,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer;

    fn update(
        &mut self,
        message: Zone::Message,
        input: Zone::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Zone::Message>;

    fn subscription<'node>(
        &'node self,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
    ) -> Subscription<Zone::Message>;
}

impl<Zone, Menu> ZoneMenu<Zone> for Menu
where
    Zone: PanelNode + 'static,
    Zone::Message: From<Menu::Message>,
    Menu: MenuNode<Zone = Zone, Message: TryFrom<Zone::Message>>,
{
    fn listed_groups(&self) -> Vec<ListedGroup> {
        self.child_keys()
            .map(|key| self[key.clone()].listed(key))
            .chain(Menu::discovered_groups())
            .collect()
    }

    fn presence(&self) -> Presence {
        MenuNode::presence(self)
    }

    fn handle_look(&self, input: Zone::ChildInput<'_>) -> MenuHandleLook {
        MenuNode::handle_look(self, input)
    }

    fn view<'node>(
        &'node self,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Zone::Message> {
        let pinned_groups = Row::with_children(self.group_views(
            self.child_input(input, config),
            config,
            clock,
            DrawPlacement::PanelItem,
        ))
        .align_y(Alignment::Center);
        Element::from(pinned_groups).map(Zone::Message::from)
    }

    fn cascade_groups<'node>(
        &'node self,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Zone::Message>> {
        self.menu_cascades(input, config, clock, layout, open_submenus)
            .into_iter()
            .map(|cascade_group| cascade_group.map(Zone::Message::from))
            .collect()
    }

    fn card<'node>(
        &'node self,
        card_target: &NodeTarget,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        self.group_card(card_target, self.child_input(input, config), config, clock)
    }

    fn update(
        &mut self,
        message: Zone::Message,
        input: Zone::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Zone::Message> {
        match Menu::Message::try_from(message) {
            Ok(message) => {
                MenuNode::update(self, message, input, config, clock).map(Zone::Message::from)
            }
            Err(_) => NodeAction::None,
        }
    }

    fn subscription<'node>(
        &'node self,
        input: Zone::ChildInput<'node>,
        config: &'node Config,
    ) -> Subscription<Zone::Message> {
        MenuNode::subscription(self, input, config).map(Zone::Message::from)
    }
}
