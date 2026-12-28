pub mod display_menu;
pub mod gaming_menu;
pub mod home_menu;
pub mod media_menu;
pub mod session_power_menu;

use std::{
    collections::{BTreeMap, HashMap},
    fmt::{self, Display, Formatter},
    ops::Index,
};

use sottomano_compositor_model::compositor_output_facts::OutputInfo;
use sottomano_panel_nodes::{
    group_indicators::node_tree::{
        NodeAction, NodeStateMessage, ZoneMenu, ZoneNode, panel_node::PanelNode,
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
use sottomano_toml_config::{Config, SecretPaths};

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
    pub menus: BTreeMap<TopEndMenuKey, Box<dyn ZoneMenu<TopEndZone>>>,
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

impl TryFrom<TopEndMessage> for DisplayMenuMessage {
    type Error = TopEndMessage;

    fn try_from(message: TopEndMessage) -> Result<Self, TopEndMessage> {
        match message {
            TopEndMessage::Display(message) => Ok(message),
            TopEndMessage::Shared(shared) => Ok(DisplayMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<DisplayMenuMessage> for TopEndMessage {
    fn from(message: DisplayMenuMessage) -> Self {
        TopEndMessage::Display(message)
    }
}

impl TryFrom<TopEndMessage> for MediaMenuMessage {
    type Error = TopEndMessage;

    fn try_from(message: TopEndMessage) -> Result<Self, TopEndMessage> {
        match message {
            TopEndMessage::Media(message) => Ok(message),
            TopEndMessage::Shared(shared) => Ok(MediaMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<MediaMenuMessage> for TopEndMessage {
    fn from(message: MediaMenuMessage) -> Self {
        TopEndMessage::Media(message)
    }
}

impl TryFrom<TopEndMessage> for GamingMenuMessage {
    type Error = TopEndMessage;

    fn try_from(message: TopEndMessage) -> Result<Self, TopEndMessage> {
        match message {
            TopEndMessage::Gaming(message) => Ok(message),
            TopEndMessage::Shared(shared) => Ok(GamingMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<GamingMenuMessage> for TopEndMessage {
    fn from(message: GamingMenuMessage) -> Self {
        TopEndMessage::Gaming(message)
    }
}

impl TryFrom<TopEndMessage> for HomeMenuMessage {
    type Error = TopEndMessage;

    fn try_from(message: TopEndMessage) -> Result<Self, TopEndMessage> {
        match message {
            TopEndMessage::Home(message) => Ok(message),
            TopEndMessage::Shared(shared) => Ok(HomeMenuMessage::Shared(shared)),
            other => Err(other),
        }
    }
}

impl From<HomeMenuMessage> for TopEndMessage {
    fn from(message: HomeMenuMessage) -> Self {
        TopEndMessage::Home(message)
    }
}

impl TryFrom<TopEndMessage> for SessionPowerMenuMessage {
    type Error = TopEndMessage;

    fn try_from(message: TopEndMessage) -> Result<Self, TopEndMessage> {
        match message {
            TopEndMessage::SessionPower(message) => Ok(message),
            TopEndMessage::Shared(shared) => Ok(SessionPowerMenuMessage::Shared(shared)),
            other => Err(other),
        }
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
        self.menus[&key].as_ref()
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
        self.menus.keys().copied()
    }
}

impl TopEndZone {
    #[must_use]
    pub fn new(config: &Config, secrets: &SecretPaths) -> Self {
        let menus: [(TopEndMenuKey, Box<dyn ZoneMenu<TopEndZone>>); 5] = [
            (
                TopEndMenuKey::SessionPower,
                Box::<SessionPowerMenu>::default(),
            ),
            (
                TopEndMenuKey::Display,
                Box::new(DisplayMenu::new(config, secrets)),
            ),
            (TopEndMenuKey::Media, Box::<MediaMenu>::default()),
            (TopEndMenuKey::Gaming, Box::<GamingMenu>::default()),
            (
                TopEndMenuKey::Home,
                Box::new(HomeMenu::new(secrets.home_assistant_token.clone())),
            ),
        ];
        Self {
            menus: BTreeMap::from(menus),
        }
    }
}

impl ZoneNode for TopEndZone {
    fn update(
        &mut self,
        message: TopEndMessage,
        input: TopEndParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<TopEndMessage> {
        let key = match &message {
            TopEndMessage::SessionPower(_) => TopEndMenuKey::SessionPower,
            TopEndMessage::Display(_) => TopEndMenuKey::Display,
            TopEndMessage::Media(_) => TopEndMenuKey::Media,
            TopEndMessage::Gaming(_) => TopEndMenuKey::Gaming,
            TopEndMessage::Home(_) => TopEndMenuKey::Home,
            TopEndMessage::Handle(hover) => {
                return NodeAction::Shell(ShellRequest::HoverCard(hover.clone()));
            }
            TopEndMessage::Shared(_) => {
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
