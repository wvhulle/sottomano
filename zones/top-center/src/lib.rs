pub mod agenda_menu;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::group_indicators::node_tree::{
    NodeStateMessage, ZoneMenu, ZoneMessageRoute, ZoneNode, panel_node::PanelNode,
};
use sottomano_surfaces::{
    hover_cards::HoverCardMessage, menu_handles::zone_menu_keys::TopCenterMenuKey,
};
use sottomano_toml_config::{Config, SecretPaths};

use crate::agenda_menu::{AgendaMenu, AgendaParentState, menu_routing::AgendaMenuMessage};

pub struct TopCenterZone {
    pub menus: BTreeMap<TopCenterMenuKey, Box<dyn ZoneMenu<TopCenterZone>>>,
}

#[derive(Debug, Clone)]
pub enum TopCenterMessage {
    Agenda(AgendaMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

impl TryFrom<TopCenterMessage> for AgendaMenuMessage {
    type Error = TopCenterMessage;

    fn try_from(message: TopCenterMessage) -> Result<Self, TopCenterMessage> {
        match message {
            TopCenterMessage::Agenda(message) => Ok(message),
            TopCenterMessage::Shared(shared) => Ok(AgendaMenuMessage::Shared(shared)),
            TopCenterMessage::Handle(hover) => Err(TopCenterMessage::Handle(hover)),
        }
    }
}

impl From<AgendaMenuMessage> for TopCenterMessage {
    fn from(message: AgendaMenuMessage) -> Self {
        TopCenterMessage::Agenda(message)
    }
}

impl From<HoverCardMessage> for TopCenterMessage {
    fn from(message: HoverCardMessage) -> Self {
        TopCenterMessage::Handle(message)
    }
}

impl Index<TopCenterMenuKey> for TopCenterZone {
    type Output = dyn ZoneMenu<TopCenterZone>;

    fn index(&self, key: TopCenterMenuKey) -> &Self::Output {
        self.menus[&key].as_ref()
    }
}

impl Display for TopCenterZone {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Top center")
    }
}

impl PanelNode for TopCenterZone {
    type ChildKey = TopCenterMenuKey;
    type Child = dyn ZoneMenu<TopCenterZone>;
    type ChildMessage = TopCenterMessage;
    type ChildInput<'parent> = AgendaParentState<'parent>;
    type Message = TopCenterMessage;

    fn child_keys(&self) -> impl Iterator<Item = TopCenterMenuKey> {
        self.menus.keys().copied()
    }
}

impl TopCenterZone {
    #[must_use]
    pub fn new(config: &Config, secrets: &SecretPaths) -> Self {
        let menus: [(TopCenterMenuKey, Box<dyn ZoneMenu<TopCenterZone>>); 1] = [(
            TopCenterMenuKey::Agenda,
            Box::new(AgendaMenu::new(config, secrets)),
        )];
        Self {
            menus: BTreeMap::from(menus),
        }
    }
}

impl ZoneNode for TopCenterZone {
    fn message_route(message: &TopCenterMessage) -> ZoneMessageRoute<TopCenterMenuKey> {
        match message {
            TopCenterMessage::Agenda(_) => ZoneMessageRoute::Menu(TopCenterMenuKey::Agenda),
            TopCenterMessage::Shared(_) => ZoneMessageRoute::EveryMenu,
            TopCenterMessage::Handle(hover) => ZoneMessageRoute::HoverCard(hover.clone()),
        }
    }

    fn menus_mut(&mut self) -> &mut BTreeMap<TopCenterMenuKey, Box<dyn ZoneMenu<TopCenterZone>>> {
        &mut self.menus
    }
}
