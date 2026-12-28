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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PanelMenuKey {
    TopStart(TopStartMenuKey),
    TopCenter(TopCenterMenuKey),
    TopEnd(TopEndMenuKey),
    BottomStart(BottomStartMenuKey),
    BottomEnd(BottomEndMenuKey),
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

impl From<GroupMenuTopic> for PanelMenuKey {
    fn from(topic: GroupMenuTopic) -> Self {
        match topic {
            GroupMenuTopic::Hardware => PanelMenuKey::TopStart(TopStartMenuKey::Hardware),
            GroupMenuTopic::Storage => PanelMenuKey::TopStart(TopStartMenuKey::Storage),
            GroupMenuTopic::Network => PanelMenuKey::TopStart(TopStartMenuKey::Network),
            GroupMenuTopic::Agenda => PanelMenuKey::TopCenter(TopCenterMenuKey::Agenda),
            GroupMenuTopic::SessionPower => PanelMenuKey::TopEnd(TopEndMenuKey::SessionPower),
            GroupMenuTopic::Display => PanelMenuKey::TopEnd(TopEndMenuKey::Display),
            GroupMenuTopic::Media => PanelMenuKey::TopEnd(TopEndMenuKey::Media),
            GroupMenuTopic::Gaming => PanelMenuKey::TopEnd(TopEndMenuKey::Gaming),
            GroupMenuTopic::Home => PanelMenuKey::TopEnd(TopEndMenuKey::Home),
            GroupMenuTopic::Applications => {
                PanelMenuKey::BottomStart(BottomStartMenuKey::Applications)
            }
            GroupMenuTopic::Settings => PanelMenuKey::BottomStart(BottomStartMenuKey::Settings),
            GroupMenuTopic::Virtualization => {
                PanelMenuKey::BottomEnd(BottomEndMenuKey::Virtualization)
            }
            GroupMenuTopic::Services => PanelMenuKey::BottomEnd(BottomEndMenuKey::Services),
            GroupMenuTopic::Session => PanelMenuKey::BottomEnd(BottomEndMenuKey::Session),
            GroupMenuTopic::WindowMenuBar => PanelMenuKey::TopStart(TopStartMenuKey::WindowMenuBar),
        }
    }
}
