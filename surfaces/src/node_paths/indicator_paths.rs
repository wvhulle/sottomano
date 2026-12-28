use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entry_app_catalog::AppCategory,
    login_session_presence::session_power_actions::{ActionFamily, SessionAction},
};

use crate::node_paths::{
    PlacedChild, agenda_paths::AgendaIndicatorPath, display_paths::DisplayIndicatorPath,
    gaming_paths::GamingIndicatorPath, hardware_paths::HardwareIndicatorPath,
    home_paths::HomeIndicatorPath, media_paths::MediaIndicatorPath,
    network_paths::NetworkIndicatorPath, services_paths::ServicesIndicatorPath,
    session_paths::SessionIndicatorPath, settings_paths::SettingsIndicatorPath,
    storage_paths::StorageIndicatorPath, virtualization_paths::VirtualizationIndicatorPath,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IndicatorPath {
    Top(TopIndicatorPath),
    Bottom(BottomIndicatorPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopIndicatorPath {
    Start(TopStartIndicatorPath),
    Center(TopCenterIndicatorPath),
    End(TopEndIndicatorPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BottomIndicatorPath {
    Start(BottomStartIndicatorPath),
    End(BottomEndIndicatorPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopStartIndicatorPath {
    Hardware(HardwareIndicatorPath),
    Storage(StorageIndicatorPath),
    Network(NetworkIndicatorPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopCenterIndicatorPath {
    Agenda(AgendaIndicatorPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopEndIndicatorPath {
    Display(DisplayIndicatorPath),
    Media(MediaIndicatorPath),
    Gaming(GamingIndicatorPath),
    Home(HomeIndicatorPath),
    SessionPower(PlacedChild<ActionFamily, SessionAction>),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BottomStartIndicatorPath {
    Applications(PlacedChild<AppCategory, String>),
    Settings(SettingsIndicatorPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BottomEndIndicatorPath {
    Virtualization(VirtualizationIndicatorPath),
    Services(ServicesIndicatorPath),
    Session(SessionIndicatorPath),
}

impl From<HardwareIndicatorPath> for IndicatorPath {
    fn from(path: HardwareIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Hardware(
            path,
        )))
    }
}

impl From<StorageIndicatorPath> for IndicatorPath {
    fn from(path: StorageIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Storage(
            path,
        )))
    }
}

impl From<NetworkIndicatorPath> for IndicatorPath {
    fn from(path: NetworkIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::Start(TopStartIndicatorPath::Network(
            path,
        )))
    }
}

impl From<ServicesIndicatorPath> for IndicatorPath {
    fn from(path: ServicesIndicatorPath) -> Self {
        IndicatorPath::Bottom(BottomIndicatorPath::End(BottomEndIndicatorPath::Services(
            path,
        )))
    }
}

impl From<VirtualizationIndicatorPath> for IndicatorPath {
    fn from(path: VirtualizationIndicatorPath) -> Self {
        IndicatorPath::Bottom(BottomIndicatorPath::End(
            BottomEndIndicatorPath::Virtualization(path),
        ))
    }
}

impl From<HomeIndicatorPath> for IndicatorPath {
    fn from(path: HomeIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Home(path)))
    }
}

impl From<MediaIndicatorPath> for IndicatorPath {
    fn from(path: MediaIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Media(path)))
    }
}

impl From<DisplayIndicatorPath> for IndicatorPath {
    fn from(path: DisplayIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Display(path)))
    }
}

impl From<GamingIndicatorPath> for IndicatorPath {
    fn from(path: GamingIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::End(TopEndIndicatorPath::Gaming(path)))
    }
}

impl From<SessionIndicatorPath> for IndicatorPath {
    fn from(path: SessionIndicatorPath) -> Self {
        IndicatorPath::Bottom(BottomIndicatorPath::End(BottomEndIndicatorPath::Session(
            path,
        )))
    }
}

impl From<AgendaIndicatorPath> for IndicatorPath {
    fn from(path: AgendaIndicatorPath) -> Self {
        IndicatorPath::Top(TopIndicatorPath::Center(TopCenterIndicatorPath::Agenda(
            path,
        )))
    }
}

impl From<SettingsIndicatorPath> for IndicatorPath {
    fn from(path: SettingsIndicatorPath) -> Self {
        IndicatorPath::Bottom(BottomIndicatorPath::Start(
            BottomStartIndicatorPath::Settings(path),
        ))
    }
}
