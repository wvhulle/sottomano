pub mod display_menu;
pub mod gaming_menu;
pub mod home_menu;
pub mod media_menu;
pub mod session_power_menu;
use std::collections::HashMap;

use iced::{Element, Subscription};
use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{DrawPlacement, NodeAction, NodeStateMessage, PanelNode},
    group_menus::{group_menu_state::GroupMenuTopic, group_menu_view::MenuHandleBadge},
    idle_chain::relative_idle_chain::ResolvedIdleChain,
    menu_update::ShellRequest,
    panel_zones::ZoneHandles,
};
use sottomano_surfaces::{background_runtime::clock::Clock, hover_cards::HoverCardMessage};
use sottomano_system_readings::desktop_windows_apps::desktop_entries::DesktopEntries;
use sottomano_toml_config::Config;

use crate::{
    display_menu::{
        DisplayMenu,
        menu_routing::{DisplayMenuFromParent, DisplayMenuMessage},
    },
    gaming_menu::{
        GamingMenu,
        gamepad_group::NetworkLinkReadings,
        menu_routing::{GamingMenuFromParent, GamingMenuMessage},
    },
    home_menu::{HomeMenu, menu_routing::HomeMenuMessage},
    media_menu::{MediaMenu, menu_routing::MediaMenuMessage},
    session_power_menu::{
        PowerMenuPresence, SessionPowerMenu, menu_routing::SessionPowerMenuMessage,
    },
};

pub struct TopEndZone {
    pub display: DisplayMenu,
    pub media: MediaMenu,
    pub gaming: GamingMenu,
    pub home: HomeMenu,
    pub session_power: SessionPowerMenu,
}

#[derive(Debug, Clone)]
pub enum TopEndMessage {
    Display(DisplayMenuMessage),
    Media(MediaMenuMessage),
    Gaming(GamingMenuMessage),
    Home(HomeMenuMessage),
    SessionPower(SessionPowerMenuMessage),
    Handle(HoverCardMessage),
    Shared(NodeStateMessage),
}

#[derive(Clone, Copy)]
pub struct TopEndFromParent<'parent> {
    pub handles: ZoneHandles<'parent>,
    pub network_links: NetworkLinkReadings<'parent>,
    pub outputs: &'parent HashMap<String, OutputInfo>,
    pub desktop_entries: &'parent DesktopEntries,
    pub idle_chain: ResolvedIdleChain,
}

impl PanelNode for TopEndZone {
    type Message = TopEndMessage;
    type FromParent<'parent> = TopEndFromParent<'parent>;
    type ParentState<'parent> = ();

    fn view<'node>(
        &'node self,
        config: &'node Config,
        clock: Clock,
        _placement: DrawPlacement,
        from_parent: Self::FromParent<'node>,
        _parent_state: Self::ParentState<'node>,
    ) -> Element<'node, TopEndMessage> {
        let handles = from_parent.handles;
        let session_power_pill = match self.session_power.menu_presence() {
            PowerMenuPresence::Shown => vec![
                handles.menu_pill(
                    config,
                    GroupMenuTopic::SessionPower,
                    MenuHandleBadge::Unbadged,
                    TopEndMessage::Handle,
                    self.session_power
                        .view(
                            config,
                            clock,
                            DrawPlacement::PanelItem,
                            from_parent.idle_chain,
                            (),
                        )
                        .map(TopEndMessage::SessionPower),
                ),
            ],
            PowerMenuPresence::Hidden => Vec::new(),
        };
        handles.strip(
            config,
            [
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Display,
                    MenuHandleBadge::Unbadged,
                    TopEndMessage::Handle,
                    self.display
                        .view(
                            config,
                            clock,
                            DrawPlacement::PanelItem,
                            DisplayMenuFromParent {
                                outputs: from_parent.outputs,
                            },
                            (),
                        )
                        .map(TopEndMessage::Display),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Media,
                    MenuHandleBadge::Unbadged,
                    TopEndMessage::Handle,
                    self.media
                        .view(
                            config,
                            clock,
                            DrawPlacement::PanelItem,
                            from_parent.desktop_entries,
                            (),
                        )
                        .map(TopEndMessage::Media),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Gaming,
                    self.gaming.handle_badge(handles.assets.icon_catalog),
                    TopEndMessage::Handle,
                    self.gaming
                        .view(
                            config,
                            clock,
                            DrawPlacement::PanelItem,
                            GamingMenuFromParent {
                                icon_catalog: handles.assets.icon_catalog,
                                network_links: from_parent.network_links,
                            },
                            (),
                        )
                        .map(TopEndMessage::Gaming),
                ),
                handles.menu_pill(
                    config,
                    GroupMenuTopic::Home,
                    MenuHandleBadge::Unbadged,
                    TopEndMessage::Handle,
                    self.home
                        .view(config, clock, DrawPlacement::PanelItem, (), ())
                        .map(TopEndMessage::Home),
                ),
            ]
            .into_iter()
            .chain(session_power_pill),
        )
    }

    fn update(
        &mut self,
        message: TopEndMessage,
        config: &Config,
        clock: Clock,
        _parent_state: Self::ParentState<'_>,
    ) -> NodeAction<TopEndMessage> {
        match message {
            TopEndMessage::Display(message) => self
                .display
                .update(message, config, clock, ())
                .map(TopEndMessage::Display),
            TopEndMessage::Media(message) => self
                .media
                .update(message, config, clock, ())
                .map(TopEndMessage::Media),
            TopEndMessage::Gaming(message) => self
                .gaming
                .update(message, config, clock, ())
                .map(TopEndMessage::Gaming),
            TopEndMessage::Home(message) => self
                .home
                .update(message, config, clock, ())
                .map(TopEndMessage::Home),
            TopEndMessage::SessionPower(message) => self
                .session_power
                .update(message, config, clock, ())
                .map(TopEndMessage::SessionPower),
            TopEndMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            TopEndMessage::Shared(shared) => NodeAction::Batch(vec![
                self.display
                    .update(
                        DisplayMenuMessage::Shared(shared.clone()),
                        config,
                        clock,
                        (),
                    )
                    .map(TopEndMessage::Display),
                self.media
                    .update(MediaMenuMessage::Shared(shared.clone()), config, clock, ())
                    .map(TopEndMessage::Media),
                self.gaming
                    .update(GamingMenuMessage::Shared(shared.clone()), config, clock, ())
                    .map(TopEndMessage::Gaming),
                self.home
                    .update(HomeMenuMessage::Shared(shared.clone()), config, clock, ())
                    .map(TopEndMessage::Home),
                self.session_power
                    .update(SessionPowerMenuMessage::Shared(shared), config, clock, ())
                    .map(TopEndMessage::SessionPower),
            ]),
        }
    }

    fn subscription(
        &self,
        config: &Config,
        _parent_state: Self::ParentState<'_>,
    ) -> Subscription<TopEndMessage> {
        Subscription::batch([
            self.display
                .subscription(config, ())
                .map(TopEndMessage::Display),
            self.media
                .subscription(config, ())
                .map(TopEndMessage::Media),
            self.gaming
                .subscription(config, ())
                .map(TopEndMessage::Gaming),
            self.home.subscription(config, ()).map(TopEndMessage::Home),
        ])
    }
}
