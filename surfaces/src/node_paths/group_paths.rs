use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    desktop_windows_apps::desktop_entry_app_catalog::AppCategory,
    login_session_presence::session_power_actions::ActionFamily,
};

use crate::menu_handles::{
    group_menu_topic::GroupMenuTopic,
    menu_group_keys::{
        AgendaGroupKey, DisplayGroupKey, GamingGroupKey, HardwareGroupKey, HomeGroupKey,
        MediaGroupKey, MenuSettingsGroupKey, NetworkGroupKey, ServicesGroupKey, SessionGroupKey,
        SettingsGroupKey, StorageGroupKey, VirtualizationGroupKey, WindowMenuBarGroupKey,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GroupPath {
    Hardware(HardwareGroupKey),
    Storage(StorageGroupKey),
    Network(NetworkGroupKey),
    Services(ServicesGroupKey),
    Virtualization(VirtualizationGroupKey),
    Home(HomeGroupKey),
    Media(MediaGroupKey),
    Display(DisplayGroupKey),
    Gaming(GamingGroupKey),
    Session(SessionGroupKey),
    Agenda(AgendaGroupKey),
    Settings(SettingsGroupKey),
    MenuSettings(MenuSettingsGroupKey),
    WindowMenuBar(WindowMenuBarGroupKey),
    SessionPower(ActionFamily),
    Applications(AppCategory),
    FrequentApplications,
}

impl From<&GroupPath> for GroupMenuTopic {
    fn from(path: &GroupPath) -> Self {
        match path {
            GroupPath::Hardware(_) => GroupMenuTopic::Hardware,
            GroupPath::Storage(_) => GroupMenuTopic::Storage,
            GroupPath::Network(_) => GroupMenuTopic::Network,
            GroupPath::Services(_) => GroupMenuTopic::Services,
            GroupPath::Virtualization(_) => GroupMenuTopic::Virtualization,
            GroupPath::Home(_) => GroupMenuTopic::Home,
            GroupPath::Media(_) => GroupMenuTopic::Media,
            GroupPath::Display(_) => GroupMenuTopic::Display,
            GroupPath::Gaming(_) => GroupMenuTopic::Gaming,
            GroupPath::Session(_) => GroupMenuTopic::Session,
            GroupPath::Agenda(_) => GroupMenuTopic::Agenda,
            GroupPath::Settings(_) | GroupPath::MenuSettings(_) => GroupMenuTopic::Settings,
            GroupPath::WindowMenuBar(_) => GroupMenuTopic::WindowMenuBar,
            GroupPath::SessionPower(_) => GroupMenuTopic::SessionPower,
            GroupPath::Applications(_) | GroupPath::FrequentApplications => {
                GroupMenuTopic::Applications
            }
        }
    }
}

impl From<HardwareGroupKey> for GroupPath {
    fn from(group_key: HardwareGroupKey) -> Self {
        GroupPath::Hardware(group_key)
    }
}

impl TryFrom<GroupPath> for HardwareGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Hardware(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<StorageGroupKey> for GroupPath {
    fn from(group_key: StorageGroupKey) -> Self {
        GroupPath::Storage(group_key)
    }
}

impl TryFrom<GroupPath> for StorageGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Storage(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<NetworkGroupKey> for GroupPath {
    fn from(group_key: NetworkGroupKey) -> Self {
        GroupPath::Network(group_key)
    }
}

impl TryFrom<GroupPath> for NetworkGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Network(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<ServicesGroupKey> for GroupPath {
    fn from(group_key: ServicesGroupKey) -> Self {
        GroupPath::Services(group_key)
    }
}

impl TryFrom<GroupPath> for ServicesGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Services(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<VirtualizationGroupKey> for GroupPath {
    fn from(group_key: VirtualizationGroupKey) -> Self {
        GroupPath::Virtualization(group_key)
    }
}

impl TryFrom<GroupPath> for VirtualizationGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Virtualization(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<HomeGroupKey> for GroupPath {
    fn from(group_key: HomeGroupKey) -> Self {
        GroupPath::Home(group_key)
    }
}

impl TryFrom<GroupPath> for HomeGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Home(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<MediaGroupKey> for GroupPath {
    fn from(group_key: MediaGroupKey) -> Self {
        GroupPath::Media(group_key)
    }
}

impl TryFrom<GroupPath> for MediaGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Media(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<DisplayGroupKey> for GroupPath {
    fn from(group_key: DisplayGroupKey) -> Self {
        GroupPath::Display(group_key)
    }
}

impl TryFrom<GroupPath> for DisplayGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Display(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<GamingGroupKey> for GroupPath {
    fn from(group_key: GamingGroupKey) -> Self {
        GroupPath::Gaming(group_key)
    }
}

impl TryFrom<GroupPath> for GamingGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Gaming(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<SessionGroupKey> for GroupPath {
    fn from(group_key: SessionGroupKey) -> Self {
        GroupPath::Session(group_key)
    }
}

impl TryFrom<GroupPath> for SessionGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Session(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<AgendaGroupKey> for GroupPath {
    fn from(group_key: AgendaGroupKey) -> Self {
        GroupPath::Agenda(group_key)
    }
}

impl TryFrom<GroupPath> for AgendaGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Agenda(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<SettingsGroupKey> for GroupPath {
    fn from(group_key: SettingsGroupKey) -> Self {
        GroupPath::Settings(group_key)
    }
}

impl TryFrom<GroupPath> for SettingsGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Settings(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<MenuSettingsGroupKey> for GroupPath {
    fn from(group_key: MenuSettingsGroupKey) -> Self {
        GroupPath::MenuSettings(group_key)
    }
}

impl TryFrom<GroupPath> for MenuSettingsGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::MenuSettings(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<WindowMenuBarGroupKey> for GroupPath {
    fn from(group_key: WindowMenuBarGroupKey) -> Self {
        GroupPath::WindowMenuBar(group_key)
    }
}

impl TryFrom<GroupPath> for WindowMenuBarGroupKey {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::WindowMenuBar(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<ActionFamily> for GroupPath {
    fn from(group_key: ActionFamily) -> Self {
        GroupPath::SessionPower(group_key)
    }
}

impl TryFrom<GroupPath> for ActionFamily {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::SessionPower(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}

impl From<AppCategory> for GroupPath {
    fn from(group_key: AppCategory) -> Self {
        GroupPath::Applications(group_key)
    }
}

impl TryFrom<GroupPath> for AppCategory {
    type Error = GroupPath;

    fn try_from(path: GroupPath) -> Result<Self, GroupPath> {
        match path {
            GroupPath::Applications(group_key) => Ok(group_key),
            other => Err(other),
        }
    }
}
