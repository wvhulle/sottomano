use std::path::PathBuf;

use sottomano_system_readings::{
    cpu_memory_compute::pci_gpu_samples::PciBusId,
    disk_storage::block_filesystem_mounts::KernelDevice,
    home_assistant_entities::AreaPlacement,
    steam_client_files::{steam_collections::SteamCollectionId, steam_log_lines::SteamAppId},
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HardwareGroupKey {
    Power,
    Compute,
    MemoryBoard,
    Gpu(PciBusId),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StorageGroupKey {
    FilesystemDiscovery,
    Filesystem(PathBuf),
    DriveDiscovery,
    Drive(KernelDevice),
    PortableDevice(String),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NetworkGroupKey {
    WifiAdapter(String),
    MobileModem(String),
    EthernetPort(String),
    BluetoothAdapter(String),
    Reachability,
    Tailnet,
    VpnTunnels,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ServicesGroupKey {
    LlamaServer,
    CiRuns,
    ClaudeUsage,
    CopilotUsage,
    OpenRouterCredit,
    SystemdManager,
    SystemJournal,
    UserJournal,
    ClamavProtection,
    PendingUpgrades,
    MessageBuses,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VirtualizationGroupKey {
    VirtualMachines,
    VirtualBoxMachines,
    VmwareMachines,
    MicrovmGuests,
    IncusInstances,
    NspawnContainers,
    LxcContainers,
    PodmanEngines,
    DockerEngines,
    ApptainerContainers,
    WaydroidContainer,
    FlatpakSandboxes,
    CgroupMemoryLimits,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum HomeGroupKey {
    Server,
    Area(AreaPlacement),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerKey {
    pub bus: String,
    pub player_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MediaGroupKey {
    Player(PlayerKey),
    Audio,
    Capture,
    VoiceDictation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DisplayGroupKey {
    Monitor,
    DarkMode,
    ColorTemperature,
    Wallpaper,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GamingGroupKey {
    Controller(String),
    ControllerDiscovery,
    SteamDownloads,
    SteamGame(SteamAppId),
    SteamTools,
    SteamCollection(SteamCollectionId),
    FilteredCollections,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SessionGroupKey {
    Clipboard,
    IdlePause,
    LoginSession,
    Tray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AgendaGroupKey {
    Clock,
    Caldav,
    Weather,
    Location,
    QuietSchedule,
    Notification,
    SessionFocus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SettingsGroupKey {
    Theme,
    Panels,
    SidebarSettings,
    Tooltips,
    NotificationPopups,
    ScreenEdge,
    Windows,
    WindowListSettings,
    LauncherSettings,
    UrgencySounds,
    CategorySounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum MenuSettingsGroupKey {
    Appearance,
    Behaviour,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum WindowMenuBarGroupKey {
    Switch,
}
