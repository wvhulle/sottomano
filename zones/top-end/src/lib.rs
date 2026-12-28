pub mod display_menu;
pub mod gaming_menu;
pub mod home_menu;
pub mod media_menu;
pub mod session_power_menu;

use std::{
    collections::HashMap,
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        MenuNode, NodeAction, NodeStateMessage, ZoneMenu, panel_node::PanelNode,
    },
    idle_chain::relative_idle_chain::ResolvedIdleChain,
    menu_update::ShellRequest,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    hover_cards::{HoverCardMessage, latest_source_value::LatestSourceValue},
    icon_catalog::drawable_icon_catalog::IconCatalog,
    menu_handles::zone_menu_keys::TopEndMenuKey,
};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entries::DesktopEntries, v4l2_camera_holders::CameraHoldersSource,
};
use sottomano_toml_config::Config;

use crate::{
    display_menu::{
        DisplayMenu, dark_mode_group::DarkModeReadings, menu_routing::DisplayMenuMessage,
    },
    gaming_menu::{GamingMenu, GamingReadings, menu_routing::GamingMenuMessage},
    home_menu::{HomeMenu, menu_routing::HomeMenuMessage},
    media_menu::{MediaMenu, audio_session::AudioSession, menu_routing::MediaMenuMessage},
    session_power_menu::{SessionPowerMenu, menu_routing::SessionPowerMenuMessage},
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
pub struct TopEndParentState<'parent> {
    pub gaming_readings: &'parent GamingReadings,
    pub audio_session: &'parent AudioSession,
    pub camera_holders: &'parent LatestSourceValue<CameraHoldersSource>,
    pub dark_mode: &'parent DarkModeReadings,
    pub idle_chain: ResolvedIdleChain,
    pub desktop_entries: &'parent DesktopEntries,
    pub outputs: &'parent HashMap<String, OutputInfo>,
    pub icon_catalog: &'parent IconCatalog,
}

impl From<DisplayMenuMessage> for TopEndMessage {
    fn from(message: DisplayMenuMessage) -> Self {
        TopEndMessage::Display(message)
    }
}

impl From<MediaMenuMessage> for TopEndMessage {
    fn from(message: MediaMenuMessage) -> Self {
        TopEndMessage::Media(message)
    }
}

impl From<GamingMenuMessage> for TopEndMessage {
    fn from(message: GamingMenuMessage) -> Self {
        TopEndMessage::Gaming(message)
    }
}

impl From<HomeMenuMessage> for TopEndMessage {
    fn from(message: HomeMenuMessage) -> Self {
        TopEndMessage::Home(message)
    }
}

impl From<SessionPowerMenuMessage> for TopEndMessage {
    fn from(message: SessionPowerMenuMessage) -> Self {
        TopEndMessage::SessionPower(message)
    }
}

impl From<HoverCardMessage> for TopEndMessage {
    fn from(message: HoverCardMessage) -> Self {
        TopEndMessage::Handle(message)
    }
}

impl Index<TopEndMenuKey> for TopEndZone {
    type Output = dyn ZoneMenu<TopEndZone>;

    fn index(&self, key: TopEndMenuKey) -> &Self::Output {
        match key {
            TopEndMenuKey::Display => &self.display,
            TopEndMenuKey::Media => &self.media,
            TopEndMenuKey::Gaming => &self.gaming,
            TopEndMenuKey::Home => &self.home,
            TopEndMenuKey::SessionPower => &self.session_power,
        }
    }
}

impl Display for TopEndZone {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Top end")
    }
}

impl PanelNode for TopEndZone {
    type ChildKey = TopEndMenuKey;
    type Child = dyn ZoneMenu<TopEndZone>;
    type ChildMessage = TopEndMessage;
    type ChildInput<'parent> = TopEndParentState<'parent>;
    type Message = TopEndMessage;

    fn child_keys(&self) -> impl Iterator<Item = TopEndMenuKey> {
        [
            TopEndMenuKey::SessionPower,
            TopEndMenuKey::Display,
            TopEndMenuKey::Media,
            TopEndMenuKey::Gaming,
            TopEndMenuKey::Home,
        ]
        .into_iter()
    }
}

impl TopEndZone {
    pub fn update(
        &mut self,
        message: TopEndMessage,
        parent_state: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TopEndMessage> {
        match message {
            TopEndMessage::Display(message) => self
                .display
                .update(message, parent_state, config, clock)
                .map(TopEndMessage::Display),
            TopEndMessage::Media(message) => self
                .media
                .update(message, parent_state, config, clock)
                .map(TopEndMessage::Media),
            TopEndMessage::Gaming(message) => self
                .gaming
                .update(message, parent_state, config, clock)
                .map(TopEndMessage::Gaming),
            TopEndMessage::Home(message) => self
                .home
                .update(message, parent_state, config, clock)
                .map(TopEndMessage::Home),
            TopEndMessage::SessionPower(message) => self
                .session_power
                .update(message, parent_state, config, clock)
                .map(TopEndMessage::SessionPower),
            TopEndMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            TopEndMessage::Shared(shared) => NodeAction::Batch(vec![
                self.display
                    .update(
                        DisplayMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(TopEndMessage::Display),
                self.media
                    .update(
                        MediaMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(TopEndMessage::Media),
                self.gaming
                    .update(
                        GamingMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(TopEndMessage::Gaming),
                self.home
                    .update(
                        HomeMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(TopEndMessage::Home),
                self.session_power
                    .update(
                        SessionPowerMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(TopEndMessage::SessionPower),
            ]),
        }
    }
}
