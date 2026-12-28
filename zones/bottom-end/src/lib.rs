pub mod services_menu;
pub mod session_menu;
pub mod virtualization_menu;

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
    menu_handles::zone_menu_keys::BottomEndMenuKey,
};
use sottomano_toml_config::{Config, SecretPaths};

use crate::{
    services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage},
    session_menu::{SessionMenu, SessionParentState, menu_routing::SessionMenuMessage},
    virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage},
};

pub struct BottomEndZone {
    pub menus: BTreeMap<BottomEndMenuKey, Box<dyn ZoneMenu<BottomEndZone>>>,
}

#[derive(Debug, Clone)]
pub enum BottomEndMessage {
    Virtualization(VirtualizationMenuMessage),
    Services(ServicesMenuMessage),
    Session(SessionMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

impl TryFrom<BottomEndMessage> for VirtualizationMenuMessage {
    type Error = BottomEndMessage;

    fn try_from(message: BottomEndMessage) -> Result<Self, BottomEndMessage> {
        match message {
            BottomEndMessage::Virtualization(message) => Ok(message),
            BottomEndMessage::Shared(shared) => Ok(VirtualizationMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<VirtualizationMenuMessage> for BottomEndMessage {
    fn from(message: VirtualizationMenuMessage) -> Self {
        BottomEndMessage::Virtualization(message)
    }
}

impl TryFrom<BottomEndMessage> for ServicesMenuMessage {
    type Error = BottomEndMessage;

    fn try_from(message: BottomEndMessage) -> Result<Self, BottomEndMessage> {
        match message {
            BottomEndMessage::Services(message) => Ok(message),
            BottomEndMessage::Shared(shared) => Ok(ServicesMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<ServicesMenuMessage> for BottomEndMessage {
    fn from(message: ServicesMenuMessage) -> Self {
        BottomEndMessage::Services(message)
    }
}

impl TryFrom<BottomEndMessage> for SessionMenuMessage {
    type Error = BottomEndMessage;

    fn try_from(message: BottomEndMessage) -> Result<Self, BottomEndMessage> {
        match message {
            BottomEndMessage::Session(message) => Ok(message),
            BottomEndMessage::Shared(shared) => Ok(SessionMenuMessage::Shared(shared)),
            other => Err(other),
        }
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
        self.menus[&key].as_ref()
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
        self.menus.keys().copied()
    }
}

impl From<&SecretPaths> for BottomEndZone {
    fn from(secrets: &SecretPaths) -> Self {
        let menus: [(BottomEndMenuKey, Box<dyn ZoneMenu<BottomEndZone>>); 3] = [
            (
                BottomEndMenuKey::Virtualization,
                Box::<VirtualizationMenu>::default(),
            ),
            (
                BottomEndMenuKey::Services,
                Box::new(ServicesMenu::new(secrets)),
            ),
            (BottomEndMenuKey::Session, Box::<SessionMenu>::default()),
        ];
        Self {
            menus: BTreeMap::from(menus),
        }
    }
}

impl ZoneNode for BottomEndZone {
    fn update(
        &mut self,
        message: BottomEndMessage,
        input: SessionParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BottomEndMessage> {
        let key = match &message {
            BottomEndMessage::Virtualization(_) => BottomEndMenuKey::Virtualization,
            BottomEndMessage::Services(_) => BottomEndMenuKey::Services,
            BottomEndMessage::Session(_) => BottomEndMenuKey::Session,
            BottomEndMessage::Handle(hover) => {
                return NodeAction::Shell(ShellRequest::HoverCard(hover.clone()));
            }
            BottomEndMessage::Shared(_) => {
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
