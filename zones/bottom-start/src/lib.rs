pub mod applications_menu;
pub mod settings_menu;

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
    pub applications: ApplicationsMenu,
    pub settings: SettingsMenu,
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

impl From<ApplicationsMenuMessage> for BottomStartMessage {
    fn from(message: ApplicationsMenuMessage) -> Self {
        BottomStartMessage::Applications(message)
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
        match key {
            BottomStartMenuKey::Applications => &self.applications,
            BottomStartMenuKey::Settings => &self.settings,
        }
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
        [
            BottomStartMenuKey::Applications,
            BottomStartMenuKey::Settings,
        ]
        .into_iter()
    }
}

impl BottomStartZone {
    pub fn update(
        &mut self,
        message: BottomStartMessage,
        parent_state: BottomStartParentState<'_>,
        config: &Config,
        clock: Clock,
    ) -> NodeAction<BottomStartMessage> {
        match message {
            BottomStartMessage::Applications(message) => self
                .applications
                .update(message, parent_state, config, clock)
                .map(BottomStartMessage::Applications),
            BottomStartMessage::Settings(message) => self
                .settings
                .update(message, parent_state, config, clock)
                .map(BottomStartMessage::Settings),
            BottomStartMessage::Handle(hover) => NodeAction::Shell(ShellRequest::HoverCard(hover)),
            BottomStartMessage::Shared(shared) => NodeAction::Batch(vec![
                self.applications
                    .update(
                        ApplicationsMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(BottomStartMessage::Applications),
                self.settings
                    .update(
                        SettingsMenuMessage::Shared(shared.clone()),
                        parent_state,
                        config,
                        clock,
                    )
                    .map(BottomStartMessage::Settings),
            ]),
        }
    }
}
