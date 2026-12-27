use std::{
    borrow::Cow,
    collections::BTreeMap,
    fmt::{Display, Formatter, Result as FmtResult},
};

use diesel::{deserialize::FromSqlRow, expression::AsExpression, sql_types::Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, AsExpression, FromSqlRow)]
#[diesel(sql_type = Text)]
pub enum IndicatorGroupFamily {
    Theme,
    ApptainerContainers,
    Audio,
    Capture,
    BluetoothAdapters,
    Caldav,
    CgroupMemoryLimits,
    CiRuns,
    ClamavProtection,
    Clipboard,
    ClaudeUsage,
    Clock,
    ColorTemperature,
    Compute,
    CopilotUsage,
    DarkMode,
    DockerEngines,
    EthernetPorts,
    FlatpakSandboxes,
    Gamepad,
    WindowMenuBarSwitch,
    Gpu,
    Menus,
    GroupMenuBehaviour,
    HomeArea,
    HomeAssistant,
    IdleTimeouts,
    IncusInstances,
    AppLaunchers,
    LauncherSettings,
    MicrovmGuests,
    LlamaServer,
    Location,
    LoginSession,
    LxcContainers,
    Media,
    MemoryBoard,
    MobileModems,
    Monitor,
    SteamDownloads,
    SteamGame,
    SteamTools,
    SteamCollection,
    SteamFilteredCollections,
    Windows,
    Notification,
    NspawnContainers,
    OpenRouterCredit,
    NotificationPopups,
    UrgencySounds,
    CategorySounds,
    Panels,
    ScreenEdge,
    Tooltips,
    WindowListSettings,
    MessageBuses,
    PendingUpgrades,
    PhysicalDrive,
    PortableDevice,
    PodmanEngines,
    Power,
    QuietSchedule,
    Reachability,
    SessionFocus,
    SessionPower,
    SidebarSettings,
    StorageSpace,
    SystemJournal,
    SystemdManager,
    Tailnet,
    Tray,
    UserJournal,
    VirtualBoxMachines,
    VirtualMachines,
    VmwareMachines,
    VoiceDictation,
    VpnTunnels,
    UnsplashWallpaper,
    WaydroidContainer,
    Weather,
    WifiAdapters,
}

impl IndicatorGroupFamily {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            IndicatorGroupFamily::Theme => "Theme",
            IndicatorGroupFamily::Audio => "Audio",
            IndicatorGroupFamily::Capture => "Capture",
            IndicatorGroupFamily::BluetoothAdapters => "Bluetooth",
            IndicatorGroupFamily::Caldav => "Calendar",
            IndicatorGroupFamily::CgroupMemoryLimits => "Memory limits",
            IndicatorGroupFamily::CiRuns => "CI runs",
            IndicatorGroupFamily::ClamavProtection => "Malware protection",
            IndicatorGroupFamily::Clipboard => "Clipboard",
            IndicatorGroupFamily::ClaudeUsage => "Claude usage",
            IndicatorGroupFamily::Clock => "Clock",
            IndicatorGroupFamily::ColorTemperature => "Color temperature",
            IndicatorGroupFamily::Compute => "Compute",
            IndicatorGroupFamily::CopilotUsage => "Copilot usage",
            IndicatorGroupFamily::DarkMode => "Dark mode",
            IndicatorGroupFamily::EthernetPorts => "Ethernet",
            IndicatorGroupFamily::Gamepad => "Gamepads",
            IndicatorGroupFamily::Gpu => "GPU",
            IndicatorGroupFamily::Menus => "Menus",
            IndicatorGroupFamily::GroupMenuBehaviour => "Menu behaviour",
            IndicatorGroupFamily::HomeArea => "Home area",
            IndicatorGroupFamily::HomeAssistant => "Home Assistant",
            IndicatorGroupFamily::IdleTimeouts => "Idle timeouts",
            IndicatorGroupFamily::LlamaServer => "Llama server",
            IndicatorGroupFamily::DockerEngines => "Docker containers",
            IndicatorGroupFamily::MicrovmGuests => "microvm.nix guests",
            IndicatorGroupFamily::IncusInstances => "Incus instances",
            IndicatorGroupFamily::AppLaunchers => "App launchers",
            IndicatorGroupFamily::LauncherSettings => "App launcher",
            IndicatorGroupFamily::LxcContainers => "LXC containers",
            IndicatorGroupFamily::FlatpakSandboxes => "Flatpak apps",
            IndicatorGroupFamily::WaydroidContainer => "Waydroid",
            IndicatorGroupFamily::UserJournal => "User journal",
            IndicatorGroupFamily::VirtualBoxMachines => "VirtualBox machines",
            IndicatorGroupFamily::VmwareMachines => "VMware machines",
            IndicatorGroupFamily::ApptainerContainers => "Apptainer containers",
            IndicatorGroupFamily::PodmanEngines => "Podman containers",
            IndicatorGroupFamily::VirtualMachines => "QEMU machines",
            IndicatorGroupFamily::NspawnContainers => "nspawn containers",
            IndicatorGroupFamily::Location => "Location",
            IndicatorGroupFamily::LoginSession => "Login session",
            IndicatorGroupFamily::Media => "Media",
            IndicatorGroupFamily::MemoryBoard => "Memory",
            IndicatorGroupFamily::MobileModems => "Mobile modem",
            IndicatorGroupFamily::SteamDownloads => "Steam downloads",
            IndicatorGroupFamily::SteamGame => "Steam game",
            IndicatorGroupFamily::SteamTools => "Steam tools",
            IndicatorGroupFamily::SteamCollection => "Steam collection",
            IndicatorGroupFamily::SteamFilteredCollections => "Steam filtered collections",
            IndicatorGroupFamily::Monitor => "Monitor",
            IndicatorGroupFamily::Windows => "Windows",
            IndicatorGroupFamily::Notification => "Notifications",
            IndicatorGroupFamily::OpenRouterCredit => "OpenRouter credit",
            IndicatorGroupFamily::NotificationPopups => "Notification popups",
            IndicatorGroupFamily::UrgencySounds => "Urgency sounds",
            IndicatorGroupFamily::CategorySounds => "Category sounds",
            IndicatorGroupFamily::Panels => "Panels",
            IndicatorGroupFamily::ScreenEdge => "Screen edge",
            IndicatorGroupFamily::Tooltips => "Tooltips",
            IndicatorGroupFamily::WindowListSettings => "Window list",
            IndicatorGroupFamily::MessageBuses => "Message buses",
            IndicatorGroupFamily::PendingUpgrades => "Pending upgrades",
            IndicatorGroupFamily::PhysicalDrive => "Drive",
            IndicatorGroupFamily::PortableDevice => "Portable device",
            IndicatorGroupFamily::Power => "Power",
            IndicatorGroupFamily::QuietSchedule => "Quiet schedule",
            IndicatorGroupFamily::Reachability => "Reachability",
            IndicatorGroupFamily::SessionFocus => "Focus session",
            IndicatorGroupFamily::SessionPower => "Power actions",
            IndicatorGroupFamily::SidebarSettings => "Sidebar",
            IndicatorGroupFamily::StorageSpace => "Filesystem",
            IndicatorGroupFamily::SystemJournal => "System journal",
            IndicatorGroupFamily::SystemdManager => "Systemd",
            IndicatorGroupFamily::Tailnet => "Tailscale",
            IndicatorGroupFamily::Tray => "Tray",
            IndicatorGroupFamily::WindowMenuBarSwitch => "App menu bar",
            IndicatorGroupFamily::VoiceDictation => "Voice dictation",
            IndicatorGroupFamily::VpnTunnels => "VPN",
            IndicatorGroupFamily::UnsplashWallpaper => "Unsplash wallpaper",
            IndicatorGroupFamily::Weather => "Weather",
            IndicatorGroupFamily::WifiAdapters => "Wi-Fi",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum IndicatorGroupInstance {
    Sole,
    Durable(Cow<'static, str>),
    Session {
        durable: Cow<'static, str>,
        session: Cow<'static, str>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IndicatorGroupKey {
    pub family: IndicatorGroupFamily,
    pub instance: IndicatorGroupInstance,
}

impl IndicatorGroupKey {
    #[must_use]
    pub const fn sole(family: IndicatorGroupFamily) -> Self {
        Self {
            family,
            instance: IndicatorGroupInstance::Sole,
        }
    }

    #[must_use]
    pub fn durable(family: IndicatorGroupFamily, durable: impl Into<Cow<'static, str>>) -> Self {
        Self {
            family,
            instance: IndicatorGroupInstance::Durable(durable.into()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeName {
    Named(Cow<'static, str>),
    Numbered {
        base_title: Cow<'static, str>,
        ordinal: u8,
    },
}

impl NodeName {
    #[must_use]
    pub const fn fixed(title: &'static str) -> Self {
        NodeName::Named(Cow::Borrowed(title))
    }

    #[must_use]
    pub fn numbered_from_second(base_title: impl Into<Cow<'static, str>>, position: usize) -> Self {
        let base_title = base_title.into();
        match u8::try_from(position + 1) {
            Ok(ordinal) if ordinal > 1 => NodeName::Numbered {
                base_title,
                ordinal,
            },
            Ok(_) | Err(_) => NodeName::Named(base_title),
        }
    }

    pub fn numbered_namesakes(
        names: impl IntoIterator<Item: Into<Cow<'static, str>>>,
    ) -> Vec<Self> {
        let mut namesake_counts: BTreeMap<Cow<'static, str>, usize> = BTreeMap::new();
        names
            .into_iter()
            .map(|name| {
                let name = name.into();
                let namesake_count = namesake_counts.entry(name.clone()).or_default();
                let title = Self::numbered_from_second(name, *namesake_count);
                *namesake_count += 1;
                title
            })
            .collect()
    }
}

impl Display for NodeName {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            NodeName::Named(title) => formatter.write_str(title),
            NodeName::Numbered {
                base_title,
                ordinal,
            } => write!(formatter, "{base_title} {ordinal}"),
        }
    }
}

impl From<&NodeName> for Cow<'static, str> {
    fn from(name: &NodeName) -> Self {
        match name {
            NodeName::Named(title) => title.clone(),
            NodeName::Numbered { .. } => Cow::Owned(name.to_string()),
        }
    }
}
