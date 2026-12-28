use crate::{
    glyph_icons::phosphor::{Phosphor, Weight},
    menu_handles::{
        menu_paths::{BottomMenuPath, MenuPath, TopMenuPath},
        zone_menu_keys::{
            BottomEndMenuKey, BottomStartMenuKey, TopCenterMenuKey, TopEndMenuKey, TopStartMenuKey,
        },
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct MenuLabel {
    pub title: &'static str,
    pub hint_letter: char,
    pub glyph: Phosphor,
}

impl From<TopStartMenuKey> for MenuLabel {
    fn from(menu_key: TopStartMenuKey) -> Self {
        match menu_key {
            TopStartMenuKey::Hardware => MenuLabel {
                title: "Hardware",
                hint_letter: 'W',
                glyph: Phosphor::Cpu(Weight::Regular),
            },
            TopStartMenuKey::Storage => MenuLabel {
                title: "Storage",
                hint_letter: 'S',
                glyph: Phosphor::HardDrives(Weight::Regular),
            },
            TopStartMenuKey::Network => MenuLabel {
                title: "Network",
                hint_letter: 'N',
                glyph: Phosphor::Network(Weight::Regular),
            },
            TopStartMenuKey::WindowMenuBar => MenuLabel {
                title: "Menu bar",
                hint_letter: 'B',
                glyph: Phosphor::AppWindow(Weight::Regular),
            },
        }
    }
}

impl From<TopCenterMenuKey> for MenuLabel {
    fn from(menu_key: TopCenterMenuKey) -> Self {
        match menu_key {
            TopCenterMenuKey::Agenda => MenuLabel {
                title: "Agenda",
                hint_letter: 'T',
                glyph: Phosphor::CalendarBlank(Weight::Regular),
            },
        }
    }
}

impl From<TopEndMenuKey> for MenuLabel {
    fn from(menu_key: TopEndMenuKey) -> Self {
        match menu_key {
            TopEndMenuKey::Display => MenuLabel {
                title: "Display",
                hint_letter: 'D',
                glyph: Phosphor::Monitor(Weight::Regular),
            },
            TopEndMenuKey::Media => MenuLabel {
                title: "Media",
                hint_letter: 'M',
                glyph: Phosphor::MonitorPlay(Weight::Regular),
            },
            TopEndMenuKey::Gaming => MenuLabel {
                title: "Gaming",
                hint_letter: 'G',
                glyph: Phosphor::Joystick(Weight::Regular),
            },
            TopEndMenuKey::Home => MenuLabel {
                title: "Home",
                hint_letter: 'O',
                glyph: Phosphor::House(Weight::Regular),
            },
            TopEndMenuKey::SessionPower => MenuLabel {
                title: "Power",
                hint_letter: 'P',
                glyph: Phosphor::Power(Weight::Regular),
            },
        }
    }
}

impl From<BottomStartMenuKey> for MenuLabel {
    fn from(menu_key: BottomStartMenuKey) -> Self {
        match menu_key {
            BottomStartMenuKey::Applications => MenuLabel {
                title: "Applications",
                hint_letter: 'A',
                glyph: Phosphor::SquaresFour(Weight::Regular),
            },
            BottomStartMenuKey::Settings => MenuLabel {
                title: "Settings",
                hint_letter: 'X',
                glyph: Phosphor::SlidersHorizontal(Weight::Regular),
            },
        }
    }
}

impl From<BottomEndMenuKey> for MenuLabel {
    fn from(menu_key: BottomEndMenuKey) -> Self {
        match menu_key {
            BottomEndMenuKey::Virtualization => MenuLabel {
                title: "Virtualization",
                hint_letter: 'V',
                glyph: Phosphor::Cube(Weight::Regular),
            },
            BottomEndMenuKey::Services => MenuLabel {
                title: "Services",
                hint_letter: 'Y',
                glyph: Phosphor::Stack(Weight::Regular),
            },
            BottomEndMenuKey::Session => MenuLabel {
                title: "Session",
                hint_letter: 'E',
                glyph: Phosphor::UserCircle(Weight::Regular),
            },
        }
    }
}

impl From<MenuPath> for MenuLabel {
    fn from(menu: MenuPath) -> Self {
        match menu {
            MenuPath::Top(TopMenuPath::Start(menu_key)) => menu_key.into(),
            MenuPath::Top(TopMenuPath::Center(menu_key)) => menu_key.into(),
            MenuPath::Top(TopMenuPath::End(menu_key)) => menu_key.into(),
            MenuPath::Bottom(BottomMenuPath::Start(menu_key)) => menu_key.into(),
            MenuPath::Bottom(BottomMenuPath::End(menu_key)) => menu_key.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnhintedLetter {
    pub letter: char,
}

impl TryFrom<char> for MenuPath {
    type Error = UnhintedLetter;

    fn try_from(letter: char) -> Result<Self, UnhintedLetter> {
        match letter {
            'A' => Ok(BottomStartMenuKey::Applications.into()),
            'B' => Ok(TopStartMenuKey::WindowMenuBar.into()),
            'D' => Ok(TopEndMenuKey::Display.into()),
            'E' => Ok(BottomEndMenuKey::Session.into()),
            'G' => Ok(TopEndMenuKey::Gaming.into()),
            'M' => Ok(TopEndMenuKey::Media.into()),
            'N' => Ok(TopStartMenuKey::Network.into()),
            'O' => Ok(TopEndMenuKey::Home.into()),
            'P' => Ok(TopEndMenuKey::SessionPower.into()),
            'S' => Ok(TopStartMenuKey::Storage.into()),
            'T' => Ok(TopCenterMenuKey::Agenda.into()),
            'V' => Ok(BottomEndMenuKey::Virtualization.into()),
            'W' => Ok(TopStartMenuKey::Hardware.into()),
            'X' => Ok(BottomStartMenuKey::Settings.into()),
            'Y' => Ok(BottomEndMenuKey::Services.into()),
            _ => Err(UnhintedLetter { letter }),
        }
    }
}
