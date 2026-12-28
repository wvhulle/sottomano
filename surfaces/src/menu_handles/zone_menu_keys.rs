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
