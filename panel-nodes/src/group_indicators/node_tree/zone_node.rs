use std::collections::BTreeMap;

use iced::Subscription;
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::HoverCardMessage};
use sottomano_toml_config::Config;

use super::{NodeAction, ZoneMenu, panel_node::PanelNode};
use crate::menu_update::ShellRequest;

pub enum ZoneMessageRoute<MenuKey> {
    Menu(MenuKey),
    EveryMenu,
    HoverCard(HoverCardMessage),
}

pub trait ZoneNode: PanelNode<Child: ZoneMenu<Self>> + Sized + 'static {
    fn message_route(message: &Self::Message) -> ZoneMessageRoute<Self::ChildKey>;

    fn menus_mut(&mut self) -> &mut BTreeMap<Self::ChildKey, Box<Self::Child>>;

    fn update(
        &mut self,
        message: Self::Message,
        input: Self::ChildInput<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<Self::Message> {
        match Self::message_route(&message) {
            ZoneMessageRoute::Menu(menu_key) => match self.menus_mut().get_mut(&menu_key) {
                Some(menu) => menu.update(message, input, config, clock),
                None => NodeAction::None,
            },
            ZoneMessageRoute::EveryMenu => self
                .menus_mut()
                .values_mut()
                .map(|menu| menu.update(message.clone(), input, config, clock))
                .collect(),
            ZoneMessageRoute::HoverCard(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
        }
    }

    fn subscription<'node>(
        &'node self,
        input: Self::ChildInput<'node>,
        config: &'node Config,
    ) -> Subscription<Self::Message> {
        Subscription::batch(
            self.child_keys()
                .map(|menu_key| self[menu_key].subscription(input, config)),
        )
    }
}
