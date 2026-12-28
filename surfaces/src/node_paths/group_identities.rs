use std::borrow::Cow;

use sottomano_system_readings::home_assistant_entities::AreaPlacement;

use super::group_paths::GroupPath;
use crate::{
    indicator_group_key::{IndicatorGroupFamily, IndicatorGroupInstance},
    menu_handles::menu_group_keys::{
        AgendaGroupKey, DisplayGroupKey, GamingGroupKey, HardwareGroupKey, HomeGroupKey,
        MediaGroupKey, NetworkGroupKey, ServicesGroupKey, SessionGroupKey, SettingsGroupKey,
        StorageGroupKey, VirtualizationGroupKey,
    },
    node_paths::group_paths::{
        BottomEndGroupPath, BottomGroupPath, BottomStartGroupPath, TopCenterGroupPath,
        TopEndGroupPath, TopGroupPath, TopStartGroupPath,
    },
};

impl From<&HardwareGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &HardwareGroupKey) -> Self {
        match group_key {
            HardwareGroupKey::Power => IndicatorGroupFamily::Power,
            HardwareGroupKey::Compute => IndicatorGroupFamily::Compute,
            HardwareGroupKey::MemoryBoard => IndicatorGroupFamily::MemoryBoard,
            HardwareGroupKey::Gpu(_) => IndicatorGroupFamily::Gpu,
        }
    }
}

impl From<&StorageGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &StorageGroupKey) -> Self {
        match group_key {
            StorageGroupKey::FilesystemDiscovery | StorageGroupKey::Filesystem(_) => {
                IndicatorGroupFamily::StorageSpace
            }
            StorageGroupKey::DriveDiscovery | StorageGroupKey::Drive(_) => {
                IndicatorGroupFamily::PhysicalDrive
            }
            StorageGroupKey::PortableDevice(_) => IndicatorGroupFamily::PortableDevice,
        }
    }
}

impl From<&NetworkGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &NetworkGroupKey) -> Self {
        match group_key {
            NetworkGroupKey::WifiAdapter(_) => IndicatorGroupFamily::WifiAdapters,
            NetworkGroupKey::MobileModem(_) => IndicatorGroupFamily::MobileModems,
            NetworkGroupKey::EthernetPort(_) => IndicatorGroupFamily::EthernetPorts,
            NetworkGroupKey::BluetoothAdapter(_) => IndicatorGroupFamily::BluetoothAdapters,
            NetworkGroupKey::Reachability => IndicatorGroupFamily::Reachability,
            NetworkGroupKey::Tailnet => IndicatorGroupFamily::Tailnet,
            NetworkGroupKey::VpnTunnels => IndicatorGroupFamily::VpnTunnels,
        }
    }
}

impl From<&ServicesGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &ServicesGroupKey) -> Self {
        match group_key {
            ServicesGroupKey::LlamaServer => IndicatorGroupFamily::LlamaServer,
            ServicesGroupKey::CiRuns => IndicatorGroupFamily::CiRuns,
            ServicesGroupKey::ClaudeUsage => IndicatorGroupFamily::ClaudeUsage,
            ServicesGroupKey::CopilotUsage => IndicatorGroupFamily::CopilotUsage,
            ServicesGroupKey::OpenRouterCredit => IndicatorGroupFamily::OpenRouterCredit,
            ServicesGroupKey::SystemdManager => IndicatorGroupFamily::SystemdManager,
            ServicesGroupKey::SystemJournal => IndicatorGroupFamily::SystemJournal,
            ServicesGroupKey::UserJournal => IndicatorGroupFamily::UserJournal,
            ServicesGroupKey::ClamavProtection => IndicatorGroupFamily::ClamavProtection,
            ServicesGroupKey::PendingUpgrades => IndicatorGroupFamily::PendingUpgrades,
            ServicesGroupKey::MessageBuses => IndicatorGroupFamily::MessageBuses,
        }
    }
}

impl From<&VirtualizationGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &VirtualizationGroupKey) -> Self {
        match group_key {
            VirtualizationGroupKey::VirtualMachines => IndicatorGroupFamily::VirtualMachines,
            VirtualizationGroupKey::VirtualBoxMachines => IndicatorGroupFamily::VirtualBoxMachines,
            VirtualizationGroupKey::VmwareMachines => IndicatorGroupFamily::VmwareMachines,
            VirtualizationGroupKey::MicrovmGuests => IndicatorGroupFamily::MicrovmGuests,
            VirtualizationGroupKey::IncusInstances => IndicatorGroupFamily::IncusInstances,
            VirtualizationGroupKey::NspawnContainers => IndicatorGroupFamily::NspawnContainers,
            VirtualizationGroupKey::LxcContainers => IndicatorGroupFamily::LxcContainers,
            VirtualizationGroupKey::PodmanEngines => IndicatorGroupFamily::PodmanEngines,
            VirtualizationGroupKey::DockerEngines => IndicatorGroupFamily::DockerEngines,
            VirtualizationGroupKey::ApptainerContainers => {
                IndicatorGroupFamily::ApptainerContainers
            }
            VirtualizationGroupKey::WaydroidContainer => IndicatorGroupFamily::WaydroidContainer,
            VirtualizationGroupKey::FlatpakSandboxes => IndicatorGroupFamily::FlatpakSandboxes,
            VirtualizationGroupKey::CgroupMemoryLimits => IndicatorGroupFamily::CgroupMemoryLimits,
        }
    }
}

impl From<&HomeGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &HomeGroupKey) -> Self {
        match group_key {
            HomeGroupKey::Server => IndicatorGroupFamily::HomeAssistant,
            HomeGroupKey::Area(_) => IndicatorGroupFamily::HomeArea,
        }
    }
}

impl From<&MediaGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &MediaGroupKey) -> Self {
        match group_key {
            MediaGroupKey::Player(_) => IndicatorGroupFamily::Media,
            MediaGroupKey::Audio => IndicatorGroupFamily::Audio,
            MediaGroupKey::Capture => IndicatorGroupFamily::Capture,
            MediaGroupKey::VoiceDictation => IndicatorGroupFamily::VoiceDictation,
        }
    }
}

impl From<&DisplayGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &DisplayGroupKey) -> Self {
        match group_key {
            DisplayGroupKey::Monitor => IndicatorGroupFamily::Monitor,
            DisplayGroupKey::DarkMode => IndicatorGroupFamily::DarkMode,
            DisplayGroupKey::ColorTemperature => IndicatorGroupFamily::ColorTemperature,
            DisplayGroupKey::Wallpaper => IndicatorGroupFamily::UnsplashWallpaper,
        }
    }
}

impl From<&GamingGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &GamingGroupKey) -> Self {
        match group_key {
            GamingGroupKey::Controller(_) | GamingGroupKey::ControllerDiscovery => {
                IndicatorGroupFamily::Gamepad
            }
            GamingGroupKey::SteamDownloads => IndicatorGroupFamily::SteamDownloads,
            GamingGroupKey::SteamGame(_) => IndicatorGroupFamily::SteamGame,
            GamingGroupKey::SteamTools => IndicatorGroupFamily::SteamTools,
            GamingGroupKey::SteamCollection(_) => IndicatorGroupFamily::SteamCollection,
            GamingGroupKey::FilteredCollections => IndicatorGroupFamily::SteamFilteredCollections,
        }
    }
}

impl From<&SessionGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &SessionGroupKey) -> Self {
        match group_key {
            SessionGroupKey::Clipboard => IndicatorGroupFamily::Clipboard,
            SessionGroupKey::IdlePause => IndicatorGroupFamily::IdleTimeouts,
            SessionGroupKey::LoginSession => IndicatorGroupFamily::LoginSession,
            SessionGroupKey::Tray => IndicatorGroupFamily::Tray,
        }
    }
}

impl From<&AgendaGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &AgendaGroupKey) -> Self {
        match group_key {
            AgendaGroupKey::Clock => IndicatorGroupFamily::Clock,
            AgendaGroupKey::Caldav => IndicatorGroupFamily::Caldav,
            AgendaGroupKey::Weather => IndicatorGroupFamily::Weather,
            AgendaGroupKey::Location => IndicatorGroupFamily::Location,
            AgendaGroupKey::QuietSchedule => IndicatorGroupFamily::QuietSchedule,
            AgendaGroupKey::Notification => IndicatorGroupFamily::Notification,
            AgendaGroupKey::SessionFocus => IndicatorGroupFamily::SessionFocus,
        }
    }
}

impl From<&SettingsGroupKey> for IndicatorGroupFamily {
    fn from(group_key: &SettingsGroupKey) -> Self {
        match group_key {
            SettingsGroupKey::Theme => IndicatorGroupFamily::Theme,
            SettingsGroupKey::Panels => IndicatorGroupFamily::Panels,
            SettingsGroupKey::SidebarSettings => IndicatorGroupFamily::SidebarSettings,
            SettingsGroupKey::Tooltips => IndicatorGroupFamily::Tooltips,
            SettingsGroupKey::NotificationPopups => IndicatorGroupFamily::NotificationPopups,
            SettingsGroupKey::ScreenEdge => IndicatorGroupFamily::ScreenEdge,
            SettingsGroupKey::Windows => IndicatorGroupFamily::Windows,
            SettingsGroupKey::WindowListSettings => IndicatorGroupFamily::WindowListSettings,
            SettingsGroupKey::LauncherSettings => IndicatorGroupFamily::LauncherSettings,
            SettingsGroupKey::UrgencySounds => IndicatorGroupFamily::UrgencySounds,
            SettingsGroupKey::CategorySounds => IndicatorGroupFamily::CategorySounds,
            SettingsGroupKey::Menus => IndicatorGroupFamily::Menus,
            SettingsGroupKey::MenuBehaviour => IndicatorGroupFamily::GroupMenuBehaviour,
            SettingsGroupKey::WindowMenuBarSwitch => IndicatorGroupFamily::WindowMenuBarSwitch,
        }
    }
}

impl From<&GroupPath> for IndicatorGroupFamily {
    fn from(path: &GroupPath) -> Self {
        match path {
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Hardware(group_key))) => {
                group_key.into()
            }
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(group_key))) => {
                group_key.into()
            }
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(group_key))) => {
                group_key.into()
            }
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Services(group_key))) => {
                group_key.into()
            }
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Virtualization(
                group_key,
            ))) => group_key.into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Home(group_key))) => group_key.into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Media(group_key))) => {
                group_key.into()
            }
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Display(group_key))) => {
                group_key.into()
            }
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(group_key))) => {
                group_key.into()
            }
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Session(group_key))) => {
                group_key.into()
            }
            GroupPath::Top(TopGroupPath::Center(TopCenterGroupPath::Agenda(group_key))) => {
                group_key.into()
            }
            GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Settings(
                group_key,
            ))) => group_key.into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::SessionPower(_))) => {
                IndicatorGroupFamily::SessionPower
            }
            GroupPath::Bottom(BottomGroupPath::Start(
                BottomStartGroupPath::Applications(_) | BottomStartGroupPath::FrequentApplications,
            )) => IndicatorGroupFamily::AppLaunchers,
        }
    }
}

impl From<&GroupPath> for IndicatorGroupInstance {
    fn from(path: &GroupPath) -> Self {
        let durable: Cow<'static, str> = match path {
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Hardware(
                HardwareGroupKey::Gpu(bus),
            ))) => bus.bus_address.clone().into(),
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(
                StorageGroupKey::Filesystem(mount_point),
            ))) => mount_point.display().to_string().into(),
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(
                StorageGroupKey::Drive(disk),
            ))) => disk.name.clone().into(),
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Storage(
                StorageGroupKey::PortableDevice(device),
            ))) => device.clone().into(),
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(
                NetworkGroupKey::WifiAdapter(adapter) | NetworkGroupKey::BluetoothAdapter(adapter),
            ))) => adapter.clone().into(),
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(
                NetworkGroupKey::MobileModem(modem),
            ))) => modem.clone().into(),
            GroupPath::Top(TopGroupPath::Start(TopStartGroupPath::Network(
                NetworkGroupKey::EthernetPort(port),
            ))) => port.clone().into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Home(HomeGroupKey::Area(
                AreaPlacement::Named { area_id, .. },
            )))) => area_id.clone().into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Home(HomeGroupKey::Area(
                AreaPlacement::Unplaced,
            )))) => "unplaced".into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Media(MediaGroupKey::Player(
                player,
            )))) => player.player_name.clone().into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(
                GamingGroupKey::Controller(controller),
            ))) => controller.clone().into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(
                GamingGroupKey::ControllerDiscovery,
            ))) => "controller_discovery".into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(
                GamingGroupKey::SteamGame(game),
            ))) => game.number.to_string().into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::Gaming(
                GamingGroupKey::SteamCollection(collection),
            ))) => collection.to_string().into(),
            GroupPath::Bottom(BottomGroupPath::End(BottomEndGroupPath::Session(
                SessionGroupKey::IdlePause,
            ))) => "chain".into(),
            GroupPath::Top(TopGroupPath::End(TopEndGroupPath::SessionPower(group))) => {
                group.title().into()
            }
            GroupPath::Bottom(BottomGroupPath::Start(BottomStartGroupPath::Applications(
                group,
            ))) => group.stored_name().into(),
            GroupPath::Bottom(BottomGroupPath::Start(
                BottomStartGroupPath::FrequentApplications,
            )) => "frequent".into(),
            GroupPath::Top(
                TopGroupPath::Start(
                    TopStartGroupPath::Hardware(
                        HardwareGroupKey::Power
                        | HardwareGroupKey::Compute
                        | HardwareGroupKey::MemoryBoard,
                    )
                    | TopStartGroupPath::Storage(
                        StorageGroupKey::FilesystemDiscovery | StorageGroupKey::DriveDiscovery,
                    )
                    | TopStartGroupPath::Network(
                        NetworkGroupKey::Reachability
                        | NetworkGroupKey::Tailnet
                        | NetworkGroupKey::VpnTunnels,
                    ),
                )
                | TopGroupPath::End(
                    TopEndGroupPath::Home(HomeGroupKey::Server)
                    | TopEndGroupPath::Media(
                        MediaGroupKey::Audio
                        | MediaGroupKey::Capture
                        | MediaGroupKey::VoiceDictation,
                    )
                    | TopEndGroupPath::Display(_)
                    | TopEndGroupPath::Gaming(
                        GamingGroupKey::SteamDownloads
                        | GamingGroupKey::SteamTools
                        | GamingGroupKey::FilteredCollections,
                    ),
                )
                | TopGroupPath::Center(TopCenterGroupPath::Agenda(_)),
            )
            | GroupPath::Bottom(
                BottomGroupPath::End(
                    BottomEndGroupPath::Services(_)
                    | BottomEndGroupPath::Virtualization(_)
                    | BottomEndGroupPath::Session(
                        SessionGroupKey::Clipboard
                        | SessionGroupKey::LoginSession
                        | SessionGroupKey::Tray,
                    ),
                )
                | BottomGroupPath::Start(BottomStartGroupPath::Settings(_)),
            ) => {
                return IndicatorGroupInstance::Sole;
            }
        };
        IndicatorGroupInstance::Durable(durable)
    }
}
