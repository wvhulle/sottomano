pub mod applications_menu;
pub mod settings_menu;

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
    menu_handles::zone_menu_keys::BottomStartMenuKey,
};
use sottomano_toml_config::Config;

use crate::{
    applications_menu::{
        ApplicationsFromParent, ApplicationsMenu, menu_routing::ApplicationsMenuMessage,
    },
    settings_menu::{SettingsMenu, SettingsParentState, menu_routing::SettingsMenuMessage},
};

pub struct BottomStartZone {
    pub menus: BTreeMap<BottomStartMenuKey, Box<dyn ZoneMenu<BottomStartZone>>>,
}

#[derive(Debug, Clone)]
pub enum BottomStartMessage {
    Applications(ApplicationsMenuMessage),
    Settings(SettingsMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct BottomStartParentState<'parent> {
    pub applications: ApplicationsFromParent<'parent>,
    pub settings: SettingsParentState<'parent>,
}

impl TryFrom<BottomStartMessage> for ApplicationsMenuMessage {
    type Error = BottomStartMessage;

    fn try_from(message: BottomStartMessage) -> Result<Self, BottomStartMessage> {
        match message {
            BottomStartMessage::Applications(message) => Ok(message),
            BottomStartMessage::Shared(shared) => Ok(ApplicationsMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<ApplicationsMenuMessage> for BottomStartMessage {
    fn from(message: ApplicationsMenuMessage) -> Self {
        BottomStartMessage::Applications(message)
    }
}

impl TryFrom<BottomStartMessage> for SettingsMenuMessage {
    type Error = BottomStartMessage;

    fn try_from(message: BottomStartMessage) -> Result<Self, BottomStartMessage> {
        match message {
            BottomStartMessage::Settings(message) => Ok(message),
            BottomStartMessage::Shared(shared) => Ok(SettingsMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<SettingsMenuMessage> for BottomStartMessage {
    fn from(message: SettingsMenuMessage) -> Self {
        BottomStartMessage::Settings(message)
    }
}

impl From<HoverCardMessage> for BottomStartMessage {
    fn from(message: HoverCardMessage) -> Self {
        BottomStartMessage::Handle(message)
    }
}

impl Index<BottomStartMenuKey> for BottomStartZone {
    type Output = dyn ZoneMenu<BottomStartZone>;

    fn index(&self, key: BottomStartMenuKey) -> &Self::Output {
        self.menus[&key].as_ref()
    }
}

impl Display for BottomStartZone {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Bottom start")
    }
}

impl PanelNode for BottomStartZone {
    type ChildKey = BottomStartMenuKey;
    type Child = dyn ZoneMenu<BottomStartZone>;
    type ChildMessage = BottomStartMessage;
    type ChildInput<'parent> = BottomStartParentState<'parent>;
    type Message = BottomStartMessage;

    fn child_keys(&self) -> impl Iterator<Item = BottomStartMenuKey> {
        self.menus.keys().copied()
    }
}

impl Default for BottomStartZone {
    fn default() -> Self {
        let menus: [(BottomStartMenuKey, Box<dyn ZoneMenu<BottomStartZone>>); 2] = [
            (
                BottomStartMenuKey::Applications,
                Box::<ApplicationsMenu>::default(),
            ),
            (BottomStartMenuKey::Settings, Box::<SettingsMenu>::default()),
        ];
        Self {
            menus: BTreeMap::from(menus),
        }
    }
}

impl ZoneNode for BottomStartZone {
    fn update(
        &mut self,
        message: BottomStartMessage,
        input: BottomStartParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BottomStartMessage> {
        let key = match &message {
            BottomStartMessage::Applications(_) => BottomStartMenuKey::Applications,
            BottomStartMessage::Settings(_) => BottomStartMenuKey::Settings,
            BottomStartMessage::Handle(hover) => {
                return NodeAction::Shell(ShellRequest::HoverCard(hover.clone()));
            }
            BottomStartMessage::Shared(_) => {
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
