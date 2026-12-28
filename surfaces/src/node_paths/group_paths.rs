use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entry_app_catalog::AppCategory,
    login_session_presence::session_power_actions::ActionFamily,
};

use crate::menu_handles::{
    menu_group_keys::{
        AgendaGroupKey, DisplayGroupKey, GamingGroupKey, HardwareGroupKey, HomeGroupKey,
        MediaGroupKey, NetworkGroupKey, ServicesGroupKey, SessionGroupKey, SettingsGroupKey,
        StorageGroupKey, VirtualizationGroupKey,
    },
    menu_paths::MenuPath,
    zone_menu_keys::{
        BottomEndMenuKey, BottomStartMenuKey, TopCenterMenuKey, TopEndMenuKey, TopStartMenuKey,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupPath {
    Top(TopGroupPath),
    Bottom(BottomGroupPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopGroupPath {
    Start(TopStartGroupPath),
    Center(TopCenterGroupPath),
    End(TopEndGroupPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BottomGroupPath {
    Start(BottomStartGroupPath),
    End(BottomEndGroupPath),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopStartGroupPath {
    Hardware(HardwareGroupKey),
    Storage(StorageGroupKey),
    Network(NetworkGroupKey),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopCenterGroupPath {
    Agenda(AgendaGroupKey),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TopEndGroupPath {
    Display(DisplayGroupKey),
    Media(MediaGroupKey),
    Gaming(GamingGroupKey),
    Home(HomeGroupKey),
    SessionPower(ActionFamily),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BottomStartGroupPath {
    Applications(AppCategory),
    Settings(SettingsGroupKey),
    FrequentApplications,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BottomEndGroupPath {
    Virtualization(VirtualizationGroupKey),
    Services(ServicesGroupKey),
    Session(SessionGroupKey),
}

impl From<&GroupPath> for MenuPath {
    fn from(path: &GroupPath) -> Self {
        match path {
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Hardware(_))) => {
                TopStartMenuKey::Hardware.into()
            }
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(_))) => {
                TopStartMenuKey::Storage.into()
            }
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(_))) => {
                TopStartMenuKey::Network.into()
            }
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Services(_))) => {
                BottomEndMenuKey::Services.into()
            }
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Virtualization(_))) => {
                BottomEndMenuKey::Virtualization.into()
            }
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Home(_))) => {
                TopEndMenuKey::Home.into()
            }
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Media(_))) => {
                TopEndMenuKey::Media.into()
            }
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Display(_))) => {
                TopEndMenuKey::Display.into()
            }
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(_))) => {
                TopEndMenuKey::Gaming.into()
            }
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Session(_))) => {
                BottomEndMenuKey::Session.into()
            }
            GroupPath::Top(TopGroupPath::Center(TopCenterGroupPath::Agenda(_))) => {
                TopCenterMenuKey::Agenda.into()
            }
            GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Settings(_))) => {
                BottomStartMenuKey::Settings.into()
            }
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::SessionPower(_))) => {
                TopEndMenuKey::SessionPower.into()
            }
            GroupPath::Bottom(BottomGroupPath::Start(
                BottomStartGroupPath::Applications(_) | BottomStartGroupPath::FrequentApplications,
            )) => BottomStartMenuKey::Applications.into(),
        }
    }
}

impl From<HardwareGroupKey> for GroupPath {
    fn from(group_key: HardwareGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Hardware(group_key)))
    }
}

impl TryFrom<GroupPath> for HardwareGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Hardware(group_key))) => {
                Ok(group_key)
            }
            other => Err(other),
        }
    }
}

impl From<StorageGroupKey> for GroupPath {
    fn from(group_key: StorageGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(group_key)))
    }
}

impl TryFrom<GroupPath> for StorageGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(group_key))) => {
                Ok(group_key)
            }
            other => Err(other),
        }
    }
}

impl From<NetworkGroupKey> for GroupPath {
    fn from(group_key: NetworkGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(group_key)))
    }
}

impl TryFrom<GroupPath> for NetworkGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(group_key))) => {
                Ok(group_key)
            }
            other => Err(other),
        }
    }
}

impl From<ServicesGroupKey> for GroupPath {
    fn from(group_key: ServicesGroupKey) -> Self {
        GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Services(
            group_key,
        )))
    }
}

impl TryFrom<GroupPath> for ServicesGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Services(group_key))) => {
                Ok(group_key)
            }
            other => Err(other),
        }
    }
}

impl From<VirtualizationGroupKey> for GroupPath {
    fn from(group_key: VirtualizationGroupKey) -> Self {
        GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Virtualization(
            group_key,
        )))
    }
}

impl TryFrom<GroupPath> for VirtualizationGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Virtualization(
                group_key,
            ))) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<HomeGroupKey> for GroupPath {
    fn from(group_key: HomeGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Home(group_key)))
    }
}

impl TryFrom<GroupPath> for HomeGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Home(group_key))) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<MediaGroupKey> for GroupPath {
    fn from(group_key: MediaGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Media(group_key)))
    }
}

impl TryFrom<GroupPath> for MediaGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Media(group_key))) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<DisplayGroupKey> for GroupPath {
    fn from(group_key: DisplayGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Display(group_key)))
    }
}

impl TryFrom<GroupPath> for DisplayGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Display(group_key))) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<GamingGroupKey> for GroupPath {
    fn from(group_key: GamingGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(group_key)))
    }
}

impl TryFrom<GroupPath> for GamingGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(group_key))) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<SessionGroupKey> for GroupPath {
    fn from(group_key: SessionGroupKey) -> Self {
        GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Session(group_key)))
    }
}

impl TryFrom<GroupPath> for SessionGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Session(group_key))) => {
                Ok(group_key)
            }
            other => Err(other),
        }
    }
}

impl From<AgendaGroupKey> for GroupPath {
    fn from(group_key: AgendaGroupKey) -> Self {
        GroupPath::Top(TopGroupPath::Center(TopCenterGroupPath::Agenda(group_key)))
    }
}

impl TryFrom<GroupPath> for AgendaGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::Center(TopCenterGroupPath::Agenda(group_key))) => {
                Ok(group_key)
            }
            other => Err(other),
        }
    }
}

impl From<SettingsGroupKey> for GroupPath {
    fn from(group_key: SettingsGroupKey) -> Self {
        GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Settings(
            group_key,
        )))
    }
}

impl TryFrom<GroupPath> for SettingsGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Settings(
                group_key,
            ))) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<ActionFamily> for GroupPath {
    fn from(group_key: ActionFamily) -> Self {
        GroupPath::Top(TopGroupPath::End(TopEndGroupPath::SessionPower(group_key)))
    }
}

impl TryFrom<GroupPath> for ActionFamily {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::SessionPower(group_key))) => {
                Ok(group_key)
            }
            other => Err(other),
        }
    }
}

impl From<AppCategory> for GroupPath {
    fn from(group_key: AppCategory) -> Self {
        GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Applications(
            group_key,
        )))
    }
}

impl TryFrom<GroupPath> for AppCategory {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Applications(
                group_key,
            ))) => Ok(group_key),
            other => Err(other),
        }
    }
}
