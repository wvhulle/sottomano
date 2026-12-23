use sottomano_surfaces::hover_cards::latest_source_value::LatestSourceValue;
use sottomano_system_readings::gamepad_steer_properties::ConnectedControllersSource;
pub mod hardware_menu;
pub mod network_menu;
pub mod storage_menu;
use iced::{Element, Subscription};
use sottomano_panel_nodes::{
    group_indicators::node_tree::{DrawPlacement, NodeAction, NodeStateMessage, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::MenuHandleLook},
    menu_update::ShellRequest,
    panel_zones::ZoneHandles,
};
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::HoverCardMessage};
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

#[derive(Clone, Copy)]
pub struct TopStartFromParent<'parent> {
    pub handles: ZoneHandles<'parent>,
    pub connected_controllers: &'parent LatestSourceValue<ConnectedControllersSource>,
}

impl PanelNode for TopStartZone {
    type Message = TopStartMessage;
    type FromParent<'parent> = TopStartFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TopStartMessage> {
        let handles = from_parent.handles;
        handles.strip(
            config,
            [
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Hardware,
                    MenuHandleLook::default(),
                    TopStartMessage::Handle,
                    self.hardware
                        .view(config, clock, DrawPlacement::PanelItem, (), ())
                        .map(TopStartMessage::Hardware),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Storage,
                    MenuHandleLook::default(),
                    TopStartMessage::Handle,
                    self.storage
                        .view(config, clock, DrawPlacement::PanelItem, (), ())
                        .map(TopStartMessage::Storage),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Network,
                    MenuHandleLook::default(),
                    TopStartMessage::Handle,
                    self.network
                        .view(
                            config,
                            clock,
                            DrawPlacement::PanelItem,
                            from_parent.connected_controllers,
                            (),
                        )
                        .map(TopStartMessage::Network),
                ),
            ],
        )
    }

    fn update(
        &mut self,
        message: TopStartMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TopStartMessage> {
        match message {
            TopStartMessage::Hardware(message) => self
                .hardware
                .update(message, config, clock, ())
                .map(TopStartMessage::Hardware),
            TopStartMessage::Storage(message) => self
                .storage
                .update(message, config, clock, ())
                .map(TopStartMessage::Storage),
            TopStartMessage::Network(message) => self
                .network
                .update(message, config, clock, ())
                .map(TopStartMessage::Network),
            TopStartMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            TopStartMessage::Shared(shared) => NodeAction::Batch(vec![
                self.hardware
                    .update(
                        HardwareMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(TopStartMessage::Hardware),
                self.storage
                    .update(
                        StorageMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(TopStartMessage::Storage),
                self.network
                    .update(
                        NetworkMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(TopStartMessage::Network),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<TopStartMessage> {
        Subscription::batch([
            self.hardware
                .subscription(config, ())
                .map(TopStartMessage::Hardware),
            self.storage
                .subscription(config, ())
                .map(TopStartMessage::Storage),
            self.network
                .subscription(config, ())
                .map(TopStartMessage::Network),
        ])
    }
}
