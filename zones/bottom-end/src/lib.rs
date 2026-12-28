pub mod services_menu;
pub mod session_menu;
pub mod virtualization_menu;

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
    menu_handles::zone_menu_keys::BottomEndMenuKey,
};
use sottomano_toml_config::Config;

use crate::{
    services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage},
    session_menu::{SessionMenu, SessionParentState, menu_routing::SessionMenuMessage},
    virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage},
};

pub struct BottomEndZone {
    pub virtualization: VirtualizationMenu,
    pub services: ServicesMenu,
    pub session: SessionMenu,
}

#[derive(Debug, Clone)]
pub enum BottomEndMessage {
    Virtualization(VirtualizationMenuMessage),
    Services(ServicesMenuMessage),
    Session(SessionMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

impl From<VirtualizationMenuMessage> for BottomEndMessage {
    fn from(message: VirtualizationMenuMessage) -> Self {
        BottomEndMessage::Virtualization(message)
    }
}

impl From<ServicesMenuMessage> for BottomEndMessage {
    fn from(message: ServicesMenuMessage) -> Self {
        BottomEndMessage::Services(message)
    }
}

impl From<SessionMenuMessage> for BottomEndMessage {
    fn from(message: SessionMenuMessage) -> Self {
        BottomEndMessage::Session(message)
    }
}

impl From<HoverCardMessage> for BottomEndMessage {
    fn from(message: HoverCardMessage) -> Self {
        BottomEndMessage::Handle(message)
    }
}

impl Index<BottomEndMenuKey> for BottomEndZone {
    type Output = dyn ZoneMenu<BottomEndZone>;

    fn index(&self, key: BottomEndMenuKey) -> &Self::Output {
        match key {
            BottomEndMenuKey::Virtualization => &self.virtualization,
            BottomEndMenuKey::Services => &self.services,
            BottomEndMenuKey::Session => &self.session,
        }
    }
}

impl Display for BottomEndZone {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Bottom end")
    }
}

impl PanelNode for BottomEndZone {
    type ChildKey = BottomEndMenuKey;
    type Child = dyn ZoneMenu<BottomEndZone>;
    type ChildMessage = BottomEndMessage;
    type ChildInput<'parent> = SessionParentState<'parent>;
    type Message = BottomEndMessage;

    fn child_keys(&self) -> impl Iterator<Item = BottomEndMenuKey> {
        [
            BottomEndMenuKey::Virtualization,
            BottomEndMenuKey::Services,
            BottomEndMenuKey::Session,
        ]
        .into_iter()
    }
}

impl BottomEndZone {
    pub fn update(
        &mut self,
        message: BottomEndMessage,
        parent_state: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BottomEndMessage> {
        match message {
            BottomEndMessage::Virtualization(message) => self
                .virtualization
                .update(message, parent_state, config, clock)
                .map(BottomEndMessage::Virtualization),
            BottomEndMessage::Services(message) => self
                .services
                .update(message, parent_state, config, clock)
                .map(BottomEndMessage::Services),
            BottomEndMessage::Session(message) => self
                .session
                .update(message, parent_state, config, clock)
                .map(BottomEndMessage::Session),
            BottomEndMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            BottomEndMessage::Shared(shared) => NodeAction::Batch(vec![
                self.virtualization
                    .update(
                        VirtualizationMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(BottomEndMessage::Virtualization),
                self.services
                    .update(
                        ServicesMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(BottomEndMessage::Services),
                self.session
                    .update(
                        SessionMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(BottomEndMessage::Session),
            ]),
        }
    }
}
