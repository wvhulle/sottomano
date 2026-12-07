pub mod services_menu;
pub mod session_menu;
pub mod virtualization_menu;
use iced::{Element, Subscription};
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::HoverCardMessage};
use sottomano_system_readings::desktop_windows_apps::window_edge_placement::Placement;
use sottomano_toml_config::Config;
use strum::IntoStaticStr;

use crate::{
    bottom_end_zone::{
        services_menu::{ServicesMenu, menu_routing::ServicesMenuMessage},
        session_menu::{
            SessionMenu,
            menu_routing::{SessionMenuFromParent, SessionMenuMessage},
        },
        virtualization_menu::{VirtualizationMenu, menu_routing::VirtualizationMenuMessage},
    },
    group_indicators::node_tree::{DrawPlacement, NodeAction, NodeStateMessage, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::MenuHandleBadge},
    panel_menus::{menu_update::ShellRequest, panel_zones::ZoneHandles},
};

pub struct BottomEndZone {
    pub virtualization: VirtualizationMenu,
    pub services: ServicesMenu,
    pub session: SessionMenu,
}

#[derive(Debug, Clone, IntoStaticStr)]
pub enum BottomEndMessage {
    Virtualization(VirtualizationMenuMessage),
    Services(ServicesMenuMessage),
    Session(SessionMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct BottomEndFromParent<'parent> {
    pub handles: ZoneHandles<'parent>,
    pub window_placement: &'parent Placement,
}

impl PanelNode for BottomEndZone {
    type Message = BottomEndMessage;
    type FromParent<'parent> = BottomEndFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, BottomEndMessage> {
        let handles = from_parent.handles;
        handles.strip(
            config,
            [
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Virtualization,
                    MenuHandleBadge::Unbadged,
                    BottomEndMessage::Handle,
                    self.virtualization
                        .view(config, clock, DrawPlacement::PanelItem, (), ())
                        .map(BottomEndMessage::Virtualization),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Services,
                    MenuHandleBadge::Unbadged,
                    BottomEndMessage::Handle,
                    self.services
                        .view(config, clock, DrawPlacement::PanelItem, (), ())
                        .map(BottomEndMessage::Services),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Session,
                    MenuHandleBadge::Unbadged,
                    BottomEndMessage::Handle,
                    self.session
                        .view(
                            config,
                            clock,
                            DrawPlacement::PanelItem,
                            SessionMenuFromParent {
                                icon_catalog: handles.assets.icon_catalog,
                                window_placement: from_parent.window_placement,
                            },
                            (),
                        )
                        .map(BottomEndMessage::Session),
                ),
            ],
        )
    }

    fn update(
        &mut self,
        message: BottomEndMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<BottomEndMessage> {
        match message {
            BottomEndMessage::Virtualization(message) => self
                .virtualization
                .update(message, config, clock, ())
                .map(BottomEndMessage::Virtualization),
            BottomEndMessage::Services(message) => self
                .services
                .update(message, config, clock, ())
                .map(BottomEndMessage::Services),
            BottomEndMessage::Session(message) => self
                .session
                .update(message, config, clock, ())
                .map(BottomEndMessage::Session),
            BottomEndMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            BottomEndMessage::Shared(shared) => NodeAction::Batch(vec![
                self.virtualization
                    .update(
                        VirtualizationMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(BottomEndMessage::Virtualization),
                self.services
                    .update(
                        ServicesMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(BottomEndMessage::Services),
                self.session
                    .update(
                        SessionMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(BottomEndMessage::Session),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<BottomEndMessage> {
        Subscription::batch([
            self.virtualization
                .subscription(config, ())
                .map(BottomEndMessage::Virtualization),
            self.services
                .subscription(config, ())
                .map(BottomEndMessage::Services),
            self.session
                .subscription(config, ())
                .map(BottomEndMessage::Session),
        ])
    }
}
