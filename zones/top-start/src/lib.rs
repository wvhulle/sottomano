pub mod hardware_menu;
pub mod network_menu;
pub mod storage_menu;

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
    background_runtime::clock::Clock,
    hover_cards::{HoverCardMessage, latest_source_value::LatestSourceValue},
    menu_handles::zone_menu_keys::TopStartMenuKey,
};
use sottomano_system_readings::gamepad_steer_properties::ConnectedControllersSource;
use sottomano_toml_config::Config;

use crate::{
    hardware_menu::{HardwareMenu, menu_routing::HardwareMenuMessage},
    network_menu::{NetworkMenu, menu_routing::NetworkMenuMessage},
    storage_menu::{StorageMenu, menu_routing::StorageMenuMessage},
};

pub struct TopStartZone {
    pub hardware: HardwareMenu,
    pub storage: StorageMenu,
    pub network: NetworkMenu,
}

#[derive(Debug, Clone)]
pub enum TopStartMessage {
    Hardware(HardwareMenuMessage),
    Storage(StorageMenuMessage),
    Network(NetworkMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

impl From<HardwareMenuMessage> for TopStartMessage {
    fn from(message: HardwareMenuMessage) -> Self {
        TopStartMessage::Hardware(message)
    }
}

impl From<StorageMenuMessage> for TopStartMessage {
    fn from(message: StorageMenuMessage) -> Self {
        TopStartMessage::Storage(message)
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
        match key {
            TopStartMenuKey::Hardware => &self.hardware,
            TopStartMenuKey::Storage => &self.storage,
            TopStartMenuKey::Network => &self.network,
        }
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
        [
            TopStartMenuKey::Hardware,
            TopStartMenuKey::Storage,
            TopStartMenuKey::Network,
        ]
        .into_iter()
    }
}

impl TopStartZone {
    pub fn update(
        &mut self,
        message: TopStartMessage,
        connected_controllers: &LatestSourceValue<ConnectedControllersSource>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TopStartMessage> {
        match message {
            TopStartMessage::Hardware(message) => self
                .hardware
                .update(message, connected_controllers, config, clock)
                .map(TopStartMessage::Hardware),
            TopStartMessage::Storage(message) => self
                .storage
                .update(message, connected_controllers, config, clock)
                .map(TopStartMessage::Storage),
            TopStartMessage::Network(message) => self
                .network
                .update(message, connected_controllers, config, clock)
                .map(TopStartMessage::Network),
            TopStartMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            TopStartMessage::Shared(shared) => NodeAction::Batch(vec![
                self.hardware
                    .update(
                        HardwareMenuMessage::Shared(shared.clone()),
                        connected_controllers,
                        config,
                        clock,
                    )
                    .map(TopStartMessage::Hardware),
                self.storage
                    .update(
                        StorageMenuMessage::Shared(shared.clone()),
                        connected_controllers,
                        config,
                        clock,
                    )
                    .map(TopStartMessage::Storage),
                self.network
                    .update(
                        NetworkMenuMessage::Shared(shared.clone()),
                        connected_controllers,
                        config,
                        clock,
                    )
                    .map(TopStartMessage::Network),
            ]),
        }
    }
}
