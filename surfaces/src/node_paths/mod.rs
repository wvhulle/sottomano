use std::{
    any::Any,
    fmt::{self, Display, Formatter},
};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entry_app_catalog::AppCategory,
    login_session_presence::session_power_actions::{ActionFamily, SessionAction},
};

use self::{
    agenda_paths::AgendaIndicatorPath, display_paths::DisplayIndicatorPath,
    gaming_paths::GamingIndicatorPath, hardware_paths::HardwareIndicatorPath,
    home_paths::HomeIndicatorPath, media_paths::MediaIndicatorPath,
    menu_settings_paths::MenuSettingsIndicatorPath, network_paths::NetworkIndicatorPath,
    services_paths::ServicesIndicatorPath, session_paths::SessionIndicatorPath,
    settings_paths::SettingsIndicatorPath, storage_paths::StorageIndicatorPath,
    virtualization_paths::VirtualizationIndicatorPath,
    window_menu_bar_paths::WindowMenuBarIndicatorPath,
};
use crate::{indicator_keys::child_identity::ChildIdentity, node_paths::group_paths::GroupPath};

pub mod agenda_paths;
pub mod display_paths;
pub mod gaming_paths;
pub mod group_identities;
pub mod group_paths;
pub mod hardware_paths;
pub mod home_paths;
pub mod media_paths;
pub mod menu_settings_paths;
pub mod network_paths;
pub mod services_paths;
pub mod session_paths;
pub mod settings_paths;
pub mod storage_paths;
pub mod virtualization_paths;
pub mod window_menu_bar_paths;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PlacedChild<GroupKey, ChildKey> {
    pub group: GroupKey,
    pub child: ChildKey,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IndicatorPath {
    Hardware(HardwareIndicatorPath),
    Storage(StorageIndicatorPath),
    Network(NetworkIndicatorPath),
    Services(ServicesIndicatorPath),
    Virtualization(VirtualizationIndicatorPath),
    Home(HomeIndicatorPath),
    Media(MediaIndicatorPath),
    Display(DisplayIndicatorPath),
    Gaming(GamingIndicatorPath),
    Session(SessionIndicatorPath),
    Agenda(AgendaIndicatorPath),
    Settings(SettingsIndicatorPath),
    MenuSettings(MenuSettingsIndicatorPath),
    WindowMenuBar(WindowMenuBarIndicatorPath),
    SessionPower(PlacedChild<ActionFamily, SessionAction>),
    Applications(PlacedChild<AppCategory, String>),
}

impl From<&IndicatorPath> for GroupPath {
    fn from(path: &IndicatorPath) -> Self {
        match path {
            IndicatorPath::Hardware(path) => GroupPath::Hardware(path.into()),
            IndicatorPath::Storage(path) => GroupPath::Storage(path.into()),
            IndicatorPath::Network(path) => GroupPath::Network(path.into()),
            IndicatorPath::Services(path) => GroupPath::Services(path.into()),
            IndicatorPath::Virtualization(path) => GroupPath::Virtualization(path.into()),
            IndicatorPath::Home(path) => GroupPath::Home(path.into()),
            IndicatorPath::Media(path) => GroupPath::Media(path.into()),
            IndicatorPath::Display(path) => GroupPath::Display(path.into()),
            IndicatorPath::Gaming(path) => GroupPath::Gaming(path.into()),
            IndicatorPath::Session(path) => GroupPath::Session(path.into()),
            IndicatorPath::Agenda(path) => GroupPath::Agenda(path.into()),
            IndicatorPath::Settings(path) => GroupPath::Settings(path.into()),
            IndicatorPath::MenuSettings(path) => GroupPath::MenuSettings(path.into()),
            IndicatorPath::WindowMenuBar(path) => GroupPath::WindowMenuBar(path.into()),
            IndicatorPath::SessionPower(path) => GroupPath::SessionPower(path.group),
            IndicatorPath::Applications(path) => GroupPath::Applications(path.group),
        }
    }
}

impl<'path> From<&'path IndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path IndicatorPath) -> Self {
        match path {
            IndicatorPath::Hardware(path) => path.into(),
            IndicatorPath::Storage(path) => path.into(),
            IndicatorPath::Network(path) => path.into(),
            IndicatorPath::Services(path) => path.into(),
            IndicatorPath::Virtualization(path) => path.into(),
            IndicatorPath::Home(path) => path.into(),
            IndicatorPath::Media(path) => path.into(),
            IndicatorPath::Display(path) => path.into(),
            IndicatorPath::Gaming(path) => path.into(),
            IndicatorPath::Session(path) => path.into(),
            IndicatorPath::Agenda(path) => path.into(),
            IndicatorPath::Settings(path) => path.into(),
            IndicatorPath::MenuSettings(path) => path.into(),
            IndicatorPath::WindowMenuBar(path) => path.into(),
            IndicatorPath::SessionPower(path) => &path.child,
            IndicatorPath::Applications(path) => &path.child,
        }
    }
}

impl IndicatorPath {
    #[must_use]
    pub fn placed<GroupKey: Clone, ChildKey: Clone>(group: &GroupKey, child: &ChildKey) -> Self
    where
        Self: From<PlacedChild<GroupKey, ChildKey>>,
    {
        Self::from(PlacedChild {
            group: group.clone(),
            child: child.clone(),
        })
    }

    #[must_use]
    pub fn typed_child<ChildKey: ChildIdentity>(&self) -> Option<&ChildKey> {
        let child: &dyn ChildIdentity = self.into();
        let child: &dyn Any = child;
        child.downcast_ref()
    }
}

impl Display for IndicatorPath {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let child: &dyn ChildIdentity = self.into();
        child.fmt(formatter)
    }
}

impl From<PlacedChild<ActionFamily, SessionAction>> for IndicatorPath {
    fn from(placed: PlacedChild<ActionFamily, SessionAction>) -> Self {
        IndicatorPath::SessionPower(placed)
    }
}

impl From<PlacedChild<AppCategory, String>> for IndicatorPath {
    fn from(placed: PlacedChild<AppCategory, String>) -> Self {
        IndicatorPath::Applications(placed)
    }
}
