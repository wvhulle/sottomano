use sottomano_surfaces::indicator_group_key::IndicatorGroupFamily;

use super::GroupMenuTopic;

#[must_use]
pub const fn family_topic(family: IndicatorGroupFamily) -> GroupMenuTopic {
    match family {
        IndicatorGroupFamily::Caldav
        | IndicatorGroupFamily::Clock
        | IndicatorGroupFamily::Location
        | IndicatorGroupFamily::Notification
        | IndicatorGroupFamily::QuietSchedule
        | IndicatorGroupFamily::SessionFocus
        | IndicatorGroupFamily::Weather => GroupMenuTopic::Agenda,
        IndicatorGroupFamily::ColorTemperature
        | IndicatorGroupFamily::DarkMode
        | IndicatorGroupFamily::Monitor
        | IndicatorGroupFamily::UnsplashWallpaper => GroupMenuTopic::Display,
        IndicatorGroupFamily::Gamepad
        | IndicatorGroupFamily::SteamDownloads
        | IndicatorGroupFamily::SteamGame
        | IndicatorGroupFamily::SteamTools
        | IndicatorGroupFamily::SteamCollection
        | IndicatorGroupFamily::SteamFilteredCollections => GroupMenuTopic::Gaming,
        IndicatorGroupFamily::HomeArea | IndicatorGroupFamily::HomeAssistant => {
            GroupMenuTopic::Home
        }
        IndicatorGroupFamily::Compute
        | IndicatorGroupFamily::Gpu
        | IndicatorGroupFamily::MemoryBoard
        | IndicatorGroupFamily::Power => GroupMenuTopic::Hardware,
        IndicatorGroupFamily::Audio
        | IndicatorGroupFamily::Capture
        | IndicatorGroupFamily::Media
        | IndicatorGroupFamily::VoiceDictation => GroupMenuTopic::Media,
        IndicatorGroupFamily::BluetoothAdapters
        | IndicatorGroupFamily::EthernetPorts
        | IndicatorGroupFamily::MobileModems
        | IndicatorGroupFamily::Reachability
        | IndicatorGroupFamily::Tailnet
        | IndicatorGroupFamily::VpnTunnels
        | IndicatorGroupFamily::WifiAdapters => GroupMenuTopic::Network,
        IndicatorGroupFamily::CiRuns
        | IndicatorGroupFamily::ClamavProtection
        | IndicatorGroupFamily::ClaudeUsage
        | IndicatorGroupFamily::CopilotUsage
        | IndicatorGroupFamily::LlamaServer
        | IndicatorGroupFamily::OpenRouterCredit
        | IndicatorGroupFamily::MessageBuses
        | IndicatorGroupFamily::PendingUpgrades
        | IndicatorGroupFamily::SystemJournal
        | IndicatorGroupFamily::SystemdManager
        | IndicatorGroupFamily::UserJournal => GroupMenuTopic::Services,
        IndicatorGroupFamily::Clipboard
        | IndicatorGroupFamily::IdleTimeouts
        | IndicatorGroupFamily::LoginSession
        | IndicatorGroupFamily::Tray => GroupMenuTopic::Session,
        IndicatorGroupFamily::AppLaunchers => GroupMenuTopic::Applications,
        IndicatorGroupFamily::Theme
        | IndicatorGroupFamily::Menus
        | IndicatorGroupFamily::GroupMenuBehaviour
        | IndicatorGroupFamily::LauncherSettings
        | IndicatorGroupFamily::Windows
        | IndicatorGroupFamily::NotificationPopups
        | IndicatorGroupFamily::UrgencySounds
        | IndicatorGroupFamily::CategorySounds
        | IndicatorGroupFamily::Panels
        | IndicatorGroupFamily::ScreenEdge
        | IndicatorGroupFamily::Tooltips
        | IndicatorGroupFamily::WindowListSettings
        | IndicatorGroupFamily::SidebarSettings => GroupMenuTopic::Settings,
        IndicatorGroupFamily::PhysicalDrive
        | IndicatorGroupFamily::PortableDevice
        | IndicatorGroupFamily::StorageSpace => GroupMenuTopic::Storage,
        IndicatorGroupFamily::ApptainerContainers
        | IndicatorGroupFamily::CgroupMemoryLimits
        | IndicatorGroupFamily::DockerEngines
        | IndicatorGroupFamily::FlatpakSandboxes
        | IndicatorGroupFamily::IncusInstances
        | IndicatorGroupFamily::MicrovmGuests
        | IndicatorGroupFamily::LxcContainers
        | IndicatorGroupFamily::NspawnContainers
        | IndicatorGroupFamily::PodmanEngines
        | IndicatorGroupFamily::VirtualBoxMachines
        | IndicatorGroupFamily::VirtualMachines
        | IndicatorGroupFamily::VmwareMachines
        | IndicatorGroupFamily::WaydroidContainer => GroupMenuTopic::Virtualization,
        IndicatorGroupFamily::WindowMenuBarSwitch => GroupMenuTopic::WindowMenuBar,
        IndicatorGroupFamily::SessionPower => GroupMenuTopic::SessionPower,
    }
}
