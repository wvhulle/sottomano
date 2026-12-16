use crate::glyph_icons::phosphor::{Phosphor, Weight};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupMenuTopic {
    Hardware,
    Storage,
    Network,
    Agenda,
    Media,
    Gaming,
    Home,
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
    pub const ALL: [GroupMenuTopic; 15] = [
        GroupMenuTopic::Hardware,
        GroupMenuTopic::Storage,
        GroupMenuTopic::Network,
        GroupMenuTopic::Agenda,
        GroupMenuTopic::Media,
        GroupMenuTopic::Gaming,
        GroupMenuTopic::Home,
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
            GroupMenuTopic::Home => "Home",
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
    pub const fn hint_letter(self) -> char {
        match self {
            GroupMenuTopic::Applications => 'A',
            GroupMenuTopic::WindowMenuBar => 'B',
            GroupMenuTopic::Display => 'D',
            GroupMenuTopic::Session => 'E',
            GroupMenuTopic::Gaming => 'G',
            GroupMenuTopic::Media => 'M',
            GroupMenuTopic::Network => 'N',
            GroupMenuTopic::Home => 'O',
            GroupMenuTopic::SessionPower => 'P',
            GroupMenuTopic::Storage => 'S',
            GroupMenuTopic::Agenda => 'T',
            GroupMenuTopic::Virtualization => 'V',
            GroupMenuTopic::Hardware => 'W',
            GroupMenuTopic::Settings => 'X',
            GroupMenuTopic::Services => 'Y',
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
            GroupMenuTopic::Home => Phosphor::House(Weight::Regular),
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnhintedLetter {
    pub letter: char,
}

impl TryFrom<char> for GroupMenuTopic {
    type Error = UnhintedLetter;

    fn try_from(letter: char) -> Result<Self, Self::Error> {
        match letter {
            'A' => Ok(GroupMenuTopic::Applications),
            'B' => Ok(GroupMenuTopic::WindowMenuBar),
            'D' => Ok(GroupMenuTopic::Display),
            'E' => Ok(GroupMenuTopic::Session),
            'G' => Ok(GroupMenuTopic::Gaming),
            'M' => Ok(GroupMenuTopic::Media),
            'N' => Ok(GroupMenuTopic::Network),
            'O' => Ok(GroupMenuTopic::Home),
            'P' => Ok(GroupMenuTopic::SessionPower),
            'S' => Ok(GroupMenuTopic::Storage),
            'T' => Ok(GroupMenuTopic::Agenda),
            'V' => Ok(GroupMenuTopic::Virtualization),
            'W' => Ok(GroupMenuTopic::Hardware),
            'X' => Ok(GroupMenuTopic::Settings),
            'Y' => Ok(GroupMenuTopic::Services),
            _ => Err(UnhintedLetter { letter }),
        }
    }
}
