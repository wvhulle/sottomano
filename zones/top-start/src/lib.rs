pub mod hardware_menu;
pub mod network_menu;
pub mod storage_menu;
pub mod window_menu_bar;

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
    background_runtime::clock::Clock,
    hover_cards::{HoverCardMessage, latest_source_value::LatestSourceValue},
    menu_handles::zone_menu_keys::TopStartMenuKey,
};
use sottomano_system_readings::gamepad_steer_properties::ConnectedControllersSource;
use sottomano_toml_config::{Config, SecretPaths};

use crate::{
    hardware_menu::{HardwareMenu, menu_routing::HardwareMenuMessage},
    network_menu::{NetworkMenu, menu_routing::NetworkMenuMessage},
    storage_menu::{StorageMenu, menu_routing::StorageMenuMessage},
    window_menu_bar::WindowMenuBarHandle,
};

pub struct TopStartZone {
    pub menus: BTreeMap<TopStartMenuKey, Box<dyn ZoneMenu<TopStartZone>>>,
}

#[derive(Debug, Clone)]
pub enum TopStartMessage {
    Hardware(HardwareMenuMessage),
    Storage(StorageMenuMessage),
    Network(NetworkMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

impl TryFrom<TopStartMessage> for HardwareMenuMessage {
    type Error = TopStartMessage;

    fn try_from(message: TopStartMessage) -> Result<Self, TopStartMessage> {
        match message {
            TopStartMessage::Hardware(message) => Ok(message),
            TopStartMessage::Shared(shared) => Ok(HardwareMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<HardwareMenuMessage> for TopStartMessage {
    fn from(message: HardwareMenuMessage) -> Self {
        TopStartMessage::Hardware(message)
    }
}

impl TryFrom<TopStartMessage> for StorageMenuMessage {
    type Error = TopStartMessage;

    fn try_from(message: TopStartMessage) -> Result<Self, TopStartMessage> {
        match message {
            TopStartMessage::Storage(message) => Ok(message),
            TopStartMessage::Shared(shared) => Ok(StorageMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<StorageMenuMessage> for TopStartMessage {
    fn from(message: StorageMenuMessage) -> Self {
        TopStartMessage::Storage(message)
    }
}

impl TryFrom<TopStartMessage> for NetworkMenuMessage {
    type Error = TopStartMessage;

    fn try_from(message: TopStartMessage) -> Result<Self, TopStartMessage> {
        match message {
            TopStartMessage::Network(message) => Ok(message),
            TopStartMessage::Shared(shared) => Ok(NetworkMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<NetworkMenuMessage> for TopStartMessage {
    fn from(message: NetworkMenuMessage) -> Self {
        TopStartMessage::Network(message)
    }
}

impl From<HoverCardMessage> for TopStartMessage {
    fn from(message: HoverCardMessage) -> Self {
        TopStartMessage::Handle(message)
    }
}

impl Index<TopStartMenuKey> for TopStartZone {
    type Output = dyn ZoneMenu<TopStartZone>;

    fn index(&self, key: TopStartMenuKey) -> &Self::Output {
        self.menus[&key].as_ref()
    }
}

impl Display for TopStartZone {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Top start")
    }
}

impl PanelNode for TopStartZone {
    type ChildKey = TopStartMenuKey;
    type Child = dyn ZoneMenu<TopStartZone>;
    type ChildMessage = TopStartMessage;
    type ChildInput<'parent> = &'parent LatestSourceValue<ConnectedControllersSource>;
    type Message = TopStartMessage;

    fn child_keys(&self) -> impl Iterator<Item = TopStartMenuKey> {
        self.menus.keys().copied()
    }
}

impl From<&SecretPaths> for TopStartZone {
    fn from(secrets: &SecretPaths) -> Self {
        let menus: [(TopStartMenuKey, Box<dyn ZoneMenu<TopStartZone>>); 4] = [
            (TopStartMenuKey::Hardware, Box::<HardwareMenu>::default()),
            (TopStartMenuKey::Storage, Box::<StorageMenu>::default()),
            (
                TopStartMenuKey::Network,
                Box::new(NetworkMenu::new(secrets.tailscale_api_token.clone())),
            ),
            (
                TopStartMenuKey::WindowMenuBar,
                Box::new(WindowMenuBarHandle),
            ),
        ];
        Self {
            menus: BTreeMap::from(menus),
        }
    }
}

impl ZoneNode for TopStartZone {
    fn update(
        &mut self,
        message: TopStartMessage,
        input: &LatestSourceValue<ConnectedControllersSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TopStartMessage> {
        let key = match &message {
            TopStartMessage::Hardware(_) => TopStartMenuKey::Hardware,
            TopStartMessage::Storage(_) => TopStartMenuKey::Storage,
            TopStartMessage::Network(_) => TopStartMenuKey::Network,
            TopStartMessage::Handle(hover) => {
                return NodeAction::Shell(ShellRequest::HoverCard(hover.clone()));
            }
            TopStartMessage::Shared(_) => {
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
