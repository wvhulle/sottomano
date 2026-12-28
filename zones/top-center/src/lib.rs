pub mod agenda_menu;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        NodeAction, NodeStateMessage, ZoneMenu, ZoneNode, panel_node::PanelNode,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::HoverCardMessage,
    menu_handles::zone_menu_keys::TopCenterMenuKey,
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
    fn update(
        &mut self,
        message: TopCenterMessage,
        input: AgendaParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TopCenterMessage> {
        let key = match &message {
            TopCenterMessage::Agenda(_) => TopCenterMenuKey::Agenda,
            TopCenterMessage::Handle(hover) => {
                return NodeAction::Shell(ShellRequest::HoverCard(hover.clone()));
            }
            TopCenterMessage::Shared(_) => {
                return self
                    .menus
                    .values_mut()
                    .map(|menu| menu.update(message.clone(), input, config, clock))
                    .collect();
            }
        };
        match self.menus.get_mut(&key) {
            Some(menu) => menu.update(message, input, config, clock),
            None => NodeAction::None,
        }
    }
}
