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
    Display,
    Media,
    Gaming,
    Home,
    SessionPower,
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
