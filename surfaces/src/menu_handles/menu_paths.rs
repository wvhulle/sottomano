use crate::menu_handles::{
    group_menu_topic::GroupMenuTopic,
    zone_menu_keys::{
        BottomEndMenuKey, BottomStartMenuKey, TopCenterMenuKey, TopEndMenuKey, TopStartMenuKey,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BarKey {
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TopZoneKey {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BottomZoneKey {
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ZonePath {
    Top(TopZoneKey),
    Bottom(BottomZoneKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TopMenuPath {
    Start(TopStartMenuKey),
    Center(TopCenterMenuKey),
    End(TopEndMenuKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BottomMenuPath {
    Start(BottomStartMenuKey),
    End(BottomEndMenuKey),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MenuPath {
    Top(TopMenuPath),
    Bottom(BottomMenuPath),
}

impl From<ZonePath> for BarKey {
    fn from(zone: ZonePath) -> Self {
        match zone {
            ZonePath::Top(_) => BarKey::Top,
            ZonePath::Bottom(_) => BarKey::Bottom,
        }
    }
}

impl From<MenuPath> for BarKey {
    fn from(menu: MenuPath) -> Self {
        match menu {
            MenuPath::Top(_) => BarKey::Top,
            MenuPath::Bottom(_) => BarKey::Bottom,
        }
    }
}

impl From<TopMenuPath> for TopZoneKey {
    fn from(menu: TopMenuPath) -> Self {
        match menu {
            TopMenuPath::Start(_) => TopZoneKey::Start,
            TopMenuPath::Center(_) => TopZoneKey::Center,
            TopMenuPath::End(_) => TopZoneKey::End,
        }
    }
}

impl From<BottomMenuPath> for BottomZoneKey {
    fn from(menu: BottomMenuPath) -> Self {
        match menu {
            BottomMenuPath::Start(_) => BottomZoneKey::Start,
            BottomMenuPath::End(_) => BottomZoneKey::End,
        }
    }
}

impl TryFrom<ZonePath> for TopZoneKey {
    type Error = ZonePath;

    fn try_from(path: ZonePath) -> Result<Self, ZonePath> {
        match path {
            ZonePath::Top(rest) => Ok(rest),
            other @ ZonePath::Bottom(_) => Err(other),
        }
    }
}

impl TryFrom<ZonePath> for BottomZoneKey {
    type Error = ZonePath;

    fn try_from(path: ZonePath) -> Result<Self, ZonePath> {
        match path {
            ZonePath::Bottom(rest) => Ok(rest),
            other @ ZonePath::Top(_) => Err(other),
        }
    }
}

impl TryFrom<MenuPath> for TopMenuPath {
    type Error = MenuPath;

    fn try_from(path: MenuPath) -> Result<Self, MenuPath> {
        match path {
            MenuPath::Top(rest) => Ok(rest),
            other @ MenuPath::Bottom(_) => Err(other),
        }
    }
}

impl TryFrom<MenuPath> for BottomMenuPath {
    type Error = MenuPath;

    fn try_from(path: MenuPath) -> Result<Self, MenuPath> {
        match path {
            MenuPath::Bottom(rest) => Ok(rest),
            other @ MenuPath::Top(_) => Err(other),
        }
    }
}

impl TryFrom<TopMenuPath> for TopStartMenuKey {
    type Error = TopMenuPath;

    fn try_from(path: TopMenuPath) -> Result<Self, TopMenuPath> {
        match path {
            TopMenuPath::Start(rest) => Ok(rest),
            other => Err(other),
        }
    }
}

impl TryFrom<TopMenuPath> for TopCenterMenuKey {
    type Error = TopMenuPath;

    fn try_from(path: TopMenuPath) -> Result<Self, TopMenuPath> {
        match path {
            TopMenuPath::Center(rest) => Ok(rest),
            other => Err(other),
        }
    }
}

impl TryFrom<TopMenuPath> for TopEndMenuKey {
    type Error = TopMenuPath;

    fn try_from(path: TopMenuPath) -> Result<Self, TopMenuPath> {
        match path {
            TopMenuPath::End(rest) => Ok(rest),
            other => Err(other),
        }
    }
}

impl TryFrom<BottomMenuPath> for BottomStartMenuKey {
    type Error = BottomMenuPath;

    fn try_from(path: BottomMenuPath) -> Result<Self, BottomMenuPath> {
        match path {
            BottomMenuPath::Start(rest) => Ok(rest),
            other @ BottomMenuPath::End(_) => Err(other),
        }
    }
}

impl TryFrom<BottomMenuPath> for BottomEndMenuKey {
    type Error = BottomMenuPath;

    fn try_from(path: BottomMenuPath) -> Result<Self, BottomMenuPath> {
        match path {
            BottomMenuPath::End(rest) => Ok(rest),
            other @ BottomMenuPath::Start(_) => Err(other),
        }
    }
}

impl From<TopStartMenuKey> for MenuPath {
    fn from(menu_key: TopStartMenuKey) -> Self {
        MenuPath::Top(TopMenuPath::Start(menu_key))
    }
}

impl From<TopCenterMenuKey> for MenuPath {
    fn from(menu_key: TopCenterMenuKey) -> Self {
        MenuPath::Top(TopMenuPath::Center(menu_key))
    }
}

impl From<TopEndMenuKey> for MenuPath {
    fn from(menu_key: TopEndMenuKey) -> Self {
        MenuPath::Top(TopMenuPath::End(menu_key))
    }
}

impl From<BottomStartMenuKey> for MenuPath {
    fn from(menu_key: BottomStartMenuKey) -> Self {
        MenuPath::Bottom(BottomMenuPath::Start(menu_key))
    }
}

impl From<BottomEndMenuKey> for MenuPath {
    fn from(menu_key: BottomEndMenuKey) -> Self {
        MenuPath::Bottom(BottomMenuPath::End(menu_key))
    }
}

impl From<GroupMenuTopic> for MenuPath {
    fn from(topic: GroupMenuTopic) -> Self {
        match topic {
            GroupMenuTopic::Hardware => MenuPath::from(TopStartMenuKey::Hardware),
            GroupMenuTopic::Storage => MenuPath::from(TopStartMenuKey::Storage),
            GroupMenuTopic::Network => MenuPath::from(TopStartMenuKey::Network),
            GroupMenuTopic::Agenda => MenuPath::from(TopCenterMenuKey::Agenda),
            GroupMenuTopic::SessionPower => MenuPath::from(TopEndMenuKey::SessionPower),
            GroupMenuTopic::Display => MenuPath::from(TopEndMenuKey::Display),
            GroupMenuTopic::Media => MenuPath::from(TopEndMenuKey::Media),
            GroupMenuTopic::Gaming => MenuPath::from(TopEndMenuKey::Gaming),
            GroupMenuTopic::Home => MenuPath::from(TopEndMenuKey::Home),
            GroupMenuTopic::Applications => MenuPath::from(BottomStartMenuKey::Applications),
            GroupMenuTopic::Settings => MenuPath::from(BottomStartMenuKey::Settings),
            GroupMenuTopic::Virtualization => MenuPath::from(BottomEndMenuKey::Virtualization),
            GroupMenuTopic::Services => MenuPath::from(BottomEndMenuKey::Services),
            GroupMenuTopic::Session => MenuPath::from(BottomEndMenuKey::Session),
            GroupMenuTopic::WindowMenuBar => MenuPath::from(TopStartMenuKey::WindowMenuBar),
        }
    }
}
