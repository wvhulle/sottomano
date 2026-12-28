use std::collections::BTreeMap;

use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription, widget::Row};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::HoverCardMessage,
    menu_handles::{group_menu_topic::GroupMenuTopic, menu_paths::MenuPath, node_key::NodeKey},
};
use sottomano_toml_config::Config;

use super::{
    CardOffer, CascadeGroup, ListedMenu, NodeAction, NodeTarget, ZoneMenu, ZoneNode,
    panel_node::PanelNode,
};
use crate::{group_menus::group_menu_view::MenuHandleLook, panel_zones::ZoneHandles};

pub enum BarMessageRoute<ZoneKey> {
    Zone(ZoneKey),
    EveryZone,
}

pub trait BarNode: PanelNode<Child: BarZone<Self>> + Sized + 'static {
    type MenuPath: Copy + Into<Self::ChildKey>;

    fn message_route(message: &Self::Message) -> BarMessageRoute<Self::ChildKey>;

    fn zones_mut(&mut self) -> &mut BTreeMap<Self::ChildKey, Box<Self::Child>>;

    fn update(
        &mut self,
        message: Self::Message,
        input: Self::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message> {
        match Self::message_route(&message) {
            BarMessageRoute::Zone(zone_key) => match self.zones_mut().get_mut(&zone_key) {
                Some(zone) => zone.update(message, input, config, clock),
                None => NodeAction::None,
            },
            BarMessageRoute::EveryZone => self
                .zones_mut()
                .values_mut()
                .map(|zone| zone.update(message.clone(), input, config, clock))
                .collect(),
        }
    }
}

pub trait BarZone<Bar: BarNode> {
    fn listed_menus(&self) -> Vec<ListedMenu>;

    fn zone_view<'node>(
        &'node self,
        handles: ZoneHandles<'node>,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Bar::Message>;

    fn menu_view<'node>(
        &'node self,
        menu: Bar::MenuPath,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Bar::Message>;

    fn handle_look(&self, menu: Bar::MenuPath, input: Bar::ChildInput<'_>) -> MenuHandleLook;

    fn cascade_groups<'node>(
        &'node self,
        menu: Bar::MenuPath,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Bar::Message>>;

    fn card<'node>(
        &'node self,
        menu: Bar::MenuPath,
        card_target: &NodeTarget,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer;

    fn update(
        &mut self,
        message: Bar::Message,
        input: Bar::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Bar::Message>;

    fn subscription<'node>(
        &'node self,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
    ) -> Subscription<Bar::Message>;
}

impl<Bar, Zone> BarZone<Bar> for Zone
where
    Bar: BarNode,
    Bar::Message: From<Zone::Message>,
    Zone: ZoneNode,
    Zone::ChildKey: Copy + Into<GroupMenuTopic> + Into<MenuPath> + TryFrom<Bar::MenuPath>,
    Zone::Message: From<HoverCardMessage> + TryFrom<Bar::Message>,
    for<'input> Zone::ChildInput<'input>: From<Bar::ChildInput<'input>>,
{
    fn listed_menus(&self) -> Vec<ListedMenu> {
        self.child_keys()
            .map(|menu_key| ListedMenu {
                path: menu_key.into(),
                topic: menu_key.into(),
                groups: self[menu_key].listed_groups(),
            })
            .collect()
    }

    fn zone_view<'node>(
        &'node self,
        handles: ZoneHandles<'node>,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Bar::Message> {
        handles
            .zone_view(self, input.into(), config, clock)
            .map(Bar::Message::from)
    }

    fn menu_view<'node>(
        &'node self,
        menu: Bar::MenuPath,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, Bar::Message> {
        match Zone::ChildKey::try_from(menu) {
            Ok(menu_key) => self[menu_key]
                .view(input.into(), config, clock)
                .map(Bar::Message::from),
            Err(_) => Row::new().into(),
        }
    }

    fn handle_look(&self, menu: Bar::MenuPath, input: Bar::ChildInput<'_>) -> MenuHandleLook {
        match Zone::ChildKey::try_from(menu) {
            Ok(menu_key) => self[menu_key].handle_look(input.into()),
            Err(_) => MenuHandleLook::default(),
        }
    }

    fn cascade_groups<'node>(
        &'node self,
        menu: Bar::MenuPath,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, Bar::Message>> {
        match Zone::ChildKey::try_from(menu) {
            Ok(menu_key) => self[menu_key]
                .cascade_groups(input.into(), config, clock, layout, open_submenus)
                .into_iter()
                .map(|cascade_group| cascade_group.map(Bar::Message::from))
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    fn card<'node>(
        &'node self,
        menu: Bar::MenuPath,
        card_target: &NodeTarget,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        match Zone::ChildKey::try_from(menu) {
            Ok(menu_key) => self[menu_key].card(card_target, input.into(), config, clock),
            Err(_) => CardOffer::NoCard,
        }
    }

    fn update(
        &mut self,
        message: Bar::Message,
        input: Bar::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Bar::Message> {
        match Zone::Message::try_from(message) {
            Ok(message) => {
                ZoneNode::update(self, message, input.into(), config, clock).map(Bar::Message::from)
            }
            Err(_) => NodeAction::None,
        }
    }

    fn subscription<'node>(
        &'node self,
        input: Bar::ChildInput<'node>,
        config: &'node Config,
    ) -> Subscription<Bar::Message> {
        ZoneNode::subscription(self, input.into(), config).map(Bar::Message::from)
    }
}
