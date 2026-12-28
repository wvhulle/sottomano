pub mod bottom_bar;
pub mod top_bar;
pub mod zone_inputs;

use corredo::popovers::MenuRowLayout;
use iced::{Element, Subscription, widget::Row};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        BarNode, BarZone, CardOffer, CascadeGroup, ListedMenu, NodeAction, NodeTarget,
        panel_node::PanelNode,
    },
    group_menus::group_menu_view::MenuHandleLook,
    panel_zones::ZoneHandles,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    menu_handles::{
        menu_paths::{MenuPath, ZonePath},
        node_key::NodeKey,
    },
};
use sottomano_toml_config::Config;

pub use self::zone_inputs::BarInput;
use crate::panel_menus::menu_routing::PanelMenusMessage;

pub trait RootBar {
    fn listed_menus(&self) -> Vec<ListedMenu>;

    fn zone_view<'node>(
        &'node self,
        zone: ZonePath,
        handles: ZoneHandles<'node>,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PanelMenusMessage>;

    fn menu_view<'node>(
        &'node self,
        menu: MenuPath,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PanelMenusMessage>;

    fn handle_look(&self, menu: MenuPath, input: BarInput<'_>) -> MenuHandleLook;

    fn cascade_groups<'node>(
        &'node self,
        menu: MenuPath,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, PanelMenusMessage>>;

    fn card<'node>(
        &'node self,
        menu: MenuPath,
        card_target: &NodeTarget,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer;

    fn update(
        &mut self,
        message: PanelMenusMessage,
        input: BarInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage>;

    fn subscription<'node>(
        &'node self,
        input: BarInput<'node>,
        config: &'node Config,
    ) -> Subscription<PanelMenusMessage>;
}

impl<Bar> RootBar for Bar
where
    Bar: BarNode + for<'input> PanelNode<ChildInput<'input> = BarInput<'input>>,
    Bar::ChildKey: TryFrom<ZonePath>,
    Bar::MenuPath: TryFrom<MenuPath>,
    Bar::Message: TryFrom<PanelMenusMessage>,
    PanelMenusMessage: From<Bar::Message>,
{
    fn listed_menus(&self) -> Vec<ListedMenu> {
        self.child_keys()
            .flat_map(|zone_key| self[zone_key].listed_menus())
            .collect()
    }

    fn zone_view<'node>(
        &'node self,
        zone: ZonePath,
        handles: ZoneHandles<'node>,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PanelMenusMessage> {
        match Bar::ChildKey::try_from(zone) {
            Ok(zone_key) => self[zone_key]
                .zone_view(handles, input, config, clock)
                .map(PanelMenusMessage::from),
            Err(_) => Row::new().into(),
        }
    }

    fn menu_view<'node>(
        &'node self,
        menu: MenuPath,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> Element<'node, PanelMenusMessage> {
        match Bar::MenuPath::try_from(menu) {
            Ok(menu) => self[menu.into()]
                .menu_view(menu, input, config, clock)
                .map(PanelMenusMessage::from),
            Err(_) => Row::new().into(),
        }
    }

    fn handle_look(&self, menu: MenuPath, input: BarInput<'_>) -> MenuHandleLook {
        match Bar::MenuPath::try_from(menu) {
            Ok(menu) => self[menu.into()].handle_look(menu, input),
            Err(_) => MenuHandleLook::default(),
        }
    }

    fn cascade_groups<'node>(
        &'node self,
        menu: MenuPath,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
        layout: MenuRowLayout,
        open_submenus: &[NodeKey],
    ) -> Vec<CascadeGroup<'node, PanelMenusMessage>> {
        match Bar::MenuPath::try_from(menu) {
            Ok(menu) => self[menu.into()]
                .cascade_groups(menu, input, config, clock, layout, open_submenus)
                .into_iter()
                .map(|cascade_group| cascade_group.map(PanelMenusMessage::from))
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    fn card<'node>(
        &'node self,
        menu: MenuPath,
        card_target: &NodeTarget,
        input: BarInput<'node>,
        config: &'node Config,
        clock: Clock,
    ) -> CardOffer {
        match Bar::MenuPath::try_from(menu) {
            Ok(menu) => self[menu.into()].card(menu, card_target, input, config, clock),
            Err(_) => CardOffer::NoCard,
        }
    }

    fn update(
        &mut self,
        message: PanelMenusMessage,
        input: BarInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<PanelMenusMessage> {
        match Bar::Message::try_from(message) {
            Ok(message) => {
                BarNode::update(self, message, input, config, clock).map(PanelMenusMessage::from)
            }
            Err(_) => NodeAction::None,
        }
    }

    fn subscription<'node>(
        &'node self,
        input: BarInput<'node>,
        config: &'node Config,
    ) -> Subscription<PanelMenusMessage> {
        Subscription::batch(
            self.child_keys()
                .map(|zone_key| self[zone_key].subscription(input, config)),
        )
        .map(PanelMenusMessage::from)
    }
}
