use crate::glyph_icons::phosphor::{Phosphor, Weight};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupMenuTopic {
    Hardware,
    Storage,
    Network,
    Agenda,
    Media,
    Gaming,
    Display,
    Virtualization,
    Services,
    Session,
    Settings,
    Applications,
    WindowMenuBar,
    SessionPower,
}

impl GroupMenuTopic {
    pub const ALL: [GroupMenuTopic; 14] = [
        GroupMenuTopic::Hardware,
        GroupMenuTopic::Storage,
        GroupMenuTopic::Network,
        GroupMenuTopic::Agenda,
        GroupMenuTopic::Media,
        GroupMenuTopic::Gaming,
        GroupMenuTopic::Display,
        GroupMenuTopic::Virtualization,
        GroupMenuTopic::Services,
        GroupMenuTopic::Session,
        GroupMenuTopic::Settings,
        GroupMenuTopic::Applications,
        GroupMenuTopic::WindowMenuBar,
        GroupMenuTopic::SessionPower,
    ];

    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            GroupMenuTopic::Hardware => "Hardware",
            GroupMenuTopic::Storage => "Storage",
            GroupMenuTopic::Network => "Network",
            GroupMenuTopic::Agenda => "Agenda",
            GroupMenuTopic::Media => "Media",
            GroupMenuTopic::Gaming => "Gaming",
            GroupMenuTopic::Display => "Display",
            GroupMenuTopic::Virtualization => "Virtualization",
            GroupMenuTopic::Services => "Services",
            GroupMenuTopic::Session => "Session",
            GroupMenuTopic::Settings => "Settings",
            GroupMenuTopic::Applications => "Applications",
            GroupMenuTopic::WindowMenuBar => "Menu bar",
            GroupMenuTopic::SessionPower => "Power",
        }
    }

    #[must_use]
    pub const fn glyph(self) -> Phosphor {
        match self {
            GroupMenuTopic::Hardware => Phosphor::Cpu(Weight::Regular),
            GroupMenuTopic::Storage => Phosphor::HardDrives(Weight::Regular),
            GroupMenuTopic::Network => Phosphor::Network(Weight::Regular),
            GroupMenuTopic::Agenda => Phosphor::CalendarBlank(Weight::Regular),
            GroupMenuTopic::Media => Phosphor::MonitorPlay(Weight::Regular),
            GroupMenuTopic::Gaming => Phosphor::Joystick(Weight::Regular),
            GroupMenuTopic::Display => Phosphor::Monitor(Weight::Regular),
            GroupMenuTopic::Virtualization => Phosphor::Cube(Weight::Regular),
            GroupMenuTopic::Services => Phosphor::Stack(Weight::Regular),
            GroupMenuTopic::Session => Phosphor::UserCircle(Weight::Regular),
            GroupMenuTopic::Settings => Phosphor::SlidersHorizontal(Weight::Regular),
            GroupMenuTopic::Applications => Phosphor::SquaresFour(Weight::Regular),
            GroupMenuTopic::WindowMenuBar => Phosphor::AppWindow(Weight::Regular),
            GroupMenuTopic::SessionPower => Phosphor::Power(Weight::Regular),
        }
    }

    #[must_use]
    pub const fn storage_key(self) -> &'static str {
        match self {
            GroupMenuTopic::Hardware => "hardware",
            GroupMenuTopic::Storage => "storage",
            GroupMenuTopic::Network => "network",
            GroupMenuTopic::Agenda => "agenda",
            GroupMenuTopic::Media => "media",
            GroupMenuTopic::Gaming => "gaming",
            GroupMenuTopic::Display => "display",
            GroupMenuTopic::Virtualization => "virtualization",
            GroupMenuTopic::Services => "services",
            GroupMenuTopic::Session => "session",
            GroupMenuTopic::Settings => "settings",
            GroupMenuTopic::Applications => "applications",
            GroupMenuTopic::WindowMenuBar => "application_menu",
            GroupMenuTopic::SessionPower => "session_power",
        }
    }
}
