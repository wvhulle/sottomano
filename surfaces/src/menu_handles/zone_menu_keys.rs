use crate::menu_handles::group_menu_topic::GroupMenuTopic;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TopStartMenuKey {
    Hardware,
    Storage,
    Network,
    WindowMenuBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TopCenterMenuKey {
    Agenda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TopEndMenuKey {
    SessionPower,
    Display,
    Media,
    Gaming,
    Home,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BottomStartMenuKey {
    Applications,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BottomEndMenuKey {
    Virtualization,
    Services,
    Session,
}

impl From<TopStartMenuKey> for GroupMenuTopic {
    fn from(menu_key: TopStartMenuKey) -> Self {
        match menu_key {
            TopStartMenuKey::Hardware => GroupMenuTopic::Hardware,
            TopStartMenuKey::Storage => GroupMenuTopic::Storage,
            TopStartMenuKey::Network => GroupMenuTopic::Network,
            TopStartMenuKey::WindowMenuBar => GroupMenuTopic::WindowMenuBar,
        }
    }
}

impl From<TopCenterMenuKey> for GroupMenuTopic {
    fn from(menu_key: TopCenterMenuKey) -> Self {
        match menu_key {
            TopCenterMenuKey::Agenda => GroupMenuTopic::Agenda,
        }
    }
}

impl From<TopEndMenuKey> for GroupMenuTopic {
    fn from(menu_key: TopEndMenuKey) -> Self {
        match menu_key {
            TopEndMenuKey::SessionPower => GroupMenuTopic::SessionPower,
            TopEndMenuKey::Display => GroupMenuTopic::Display,
            TopEndMenuKey::Media => GroupMenuTopic::Media,
            TopEndMenuKey::Gaming => GroupMenuTopic::Gaming,
            TopEndMenuKey::Home => GroupMenuTopic::Home,
        }
    }
}

impl From<BottomStartMenuKey> for GroupMenuTopic {
    fn from(menu_key: BottomStartMenuKey) -> Self {
        match menu_key {
            BottomStartMenuKey::Applications => GroupMenuTopic::Applications,
            BottomStartMenuKey::Settings => GroupMenuTopic::Settings,
        }
    }
}

impl From<BottomEndMenuKey> for GroupMenuTopic {
    fn from(menu_key: BottomEndMenuKey) -> Self {
        match menu_key {
            BottomEndMenuKey::Virtualization => GroupMenuTopic::Virtualization,
            BottomEndMenuKey::Services => GroupMenuTopic::Services,
            BottomEndMenuKey::Session => GroupMenuTopic::Session,
        }
    }
}
