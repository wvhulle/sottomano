pub mod agenda_menu;

use std::{
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        MenuNode, NodeAction, NodeStateMessage, ZoneMenu, panel_node::PanelNode,
    },
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock, hover_cards::HoverCardMessage,
    menu_handles::zone_menu_keys::TopCenterMenuKey,
};
use sottomano_toml_config::Config;

use crate::agenda_menu::{AgendaMenu, AgendaParentState, menu_routing::AgendaMenuMessage};

pub struct TopCenterZone {
    pub agenda: AgendaMenu,
}

#[derive(Debug, Clone)]
pub enum TopCenterMessage {
    Agenda(AgendaMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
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
        match key {
            TopCenterMenuKey::Agenda => &self.agenda,
        }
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
        [TopCenterMenuKey::Agenda].into_iter()
    }
}

impl TopCenterZone {
    pub fn update(
        &mut self,
        message: TopCenterMessage,
        parent_state: AgendaParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TopCenterMessage> {
        match message {
            TopCenterMessage::Agenda(message) => self
                .agenda
                .update(message, parent_state, config, clock)
                .map(TopCenterMessage::Agenda),
            TopCenterMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            TopCenterMessage::Shared(shared) => NodeAction::Batch(vec![
                self.agenda
                    .update(
                        AgendaMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(TopCenterMessage::Agenda),
            ]),
        }
    }
}
