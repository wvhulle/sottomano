use diesel::{
    deserialize::{self, FromSql},
    serialize::{self, IsNull, Output, ToSql},
    sql_types::Text,
    sqlite::{Sqlite, SqliteValue},
};
use sottomano_system_readings::sqlite_state_store::UnknownStoredName;

use crate::{
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_key::IndicatorGroupFamily,
};

impl IndicatorGroupFamily {
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            IndicatorGroupFamily::Theme => "appearance_presets",
            IndicatorGroupFamily::ApptainerContainers => "apptainer_containers",
            IndicatorGroupFamily::Audio => "audio",
            IndicatorGroupFamily::Capture => "capture",
            IndicatorGroupFamily::BluetoothAdapters => "bluetooth_adapters",
            IndicatorGroupFamily::Caldav => "caldav",
            IndicatorGroupFamily::CgroupMemoryLimits => "cgroup_memory_limits",
            IndicatorGroupFamily::CiRuns => "ci_runs",
            IndicatorGroupFamily::ClaudeUsage => "claude_usage",
            IndicatorGroupFamily::Clock => "clock",
            IndicatorGroupFamily::ColorTemperature => "color_temperature",
            IndicatorGroupFamily::Compute => "compute",
            IndicatorGroupFamily::CopilotUsage => "copilot_usage",
            IndicatorGroupFamily::DarkMode => "dark_mode",
            IndicatorGroupFamily::DockerEngines => "docker_engines",
            IndicatorGroupFamily::EthernetPorts => "ethernet_ports",
            IndicatorGroupFamily::FlatpakSandboxes => "flatpak_sandboxes",
            IndicatorGroupFamily::Gamepad => "gamepad",
            IndicatorGroupFamily::WindowMenuBarSwitch => "global_menu_switch",
            IndicatorGroupFamily::Gpu => "gpu",
            IndicatorGroupFamily::Menus => "group_menu_settings",
            IndicatorGroupFamily::GroupMenuBehaviour => "group_menu_behaviour",
            IndicatorGroupFamily::HomeArea => "home_area",
            IndicatorGroupFamily::HomeAssistant => "home_assistant",
            IndicatorGroupFamily::IdleTimeouts => "idle_timeouts",
            IndicatorGroupFamily::IncusInstances => "incus_instances",
            IndicatorGroupFamily::AppLaunchers => "app_launchers",
            IndicatorGroupFamily::LauncherSettings => "launcher_settings",
            IndicatorGroupFamily::MicrovmGuests => "microvm_guests",
            IndicatorGroupFamily::LlamaServer => "llama_server",
            IndicatorGroupFamily::Location => "location",
            IndicatorGroupFamily::LoginSession => "login_session",
            IndicatorGroupFamily::LxcContainers => "lxc_containers",
            IndicatorGroupFamily::Media => "media",
            IndicatorGroupFamily::MemoryBoard => "memory_board",
            IndicatorGroupFamily::MobileModems => "mobile_modems",
            IndicatorGroupFamily::Monitor => "monitor",
            IndicatorGroupFamily::SteamDownloads => "steam_downloads",
            IndicatorGroupFamily::SteamGame => "steam_game",
            IndicatorGroupFamily::SteamTools => "steam_tools",
            IndicatorGroupFamily::SteamCollection => "steam_collection",
            IndicatorGroupFamily::SteamFilteredCollections => "steam_filtered_collections",
            IndicatorGroupFamily::Windows => "compositor_styling",
            IndicatorGroupFamily::Notification => "notification",
            IndicatorGroupFamily::NspawnContainers => "nspawn_containers",
            IndicatorGroupFamily::OpenRouterCredit => "open_router_credit",
            IndicatorGroupFamily::NotificationPopups => "notification_settings",
            IndicatorGroupFamily::UrgencySounds => "urgency_sounds",
            IndicatorGroupFamily::CategorySounds => "category_sounds",
            IndicatorGroupFamily::Panels => "panel_settings",
            IndicatorGroupFamily::ScreenEdge => "screen_edge",
            IndicatorGroupFamily::Tooltips => "tooltip_settings",
            IndicatorGroupFamily::WindowListSettings => "window_list_settings",
            IndicatorGroupFamily::MessageBuses => "message_buses",
            IndicatorGroupFamily::PendingUpgrades => "pending_upgrades",
            IndicatorGroupFamily::ClamavProtection => "clamav_protection",
            IndicatorGroupFamily::Clipboard => "clipboard",
            IndicatorGroupFamily::PhysicalDrive => "physical_drive",
            IndicatorGroupFamily::PortableDevice => "portable_device",
            IndicatorGroupFamily::PodmanEngines => "podman_engines",
            IndicatorGroupFamily::Power => "power",
            IndicatorGroupFamily::QuietSchedule => "quiet_schedule",
            IndicatorGroupFamily::Reachability => "reachability",
            IndicatorGroupFamily::SessionFocus => "session_focus",
            IndicatorGroupFamily::SessionPower => "session_power",
            IndicatorGroupFamily::SidebarSettings => "sidebar_settings",
            IndicatorGroupFamily::StorageSpace => "storage_space",
            IndicatorGroupFamily::SystemJournal => "system_journal",
            IndicatorGroupFamily::SystemdManager => "systemd_manager",
            IndicatorGroupFamily::Tailnet => "tailnet",
            IndicatorGroupFamily::Tray => "tray",
            IndicatorGroupFamily::UserJournal => "user_journal",
            IndicatorGroupFamily::VirtualBoxMachines => "virtual_box_machines",
            IndicatorGroupFamily::VirtualMachines => "virtual_machines",
            IndicatorGroupFamily::VmwareMachines => "vmware_machines",
            IndicatorGroupFamily::VoiceDictation => "voice_dictation",
            IndicatorGroupFamily::VpnTunnels => "vpn_tunnels",
            IndicatorGroupFamily::UnsplashWallpaper => "wallpaper",
            IndicatorGroupFamily::WaydroidContainer => "waydroid_container",
            IndicatorGroupFamily::Weather => "weather",
            IndicatorGroupFamily::WifiAdapters => "wifi_adapters",
        }
    }
}

impl ToSql<Text, Sqlite> for IndicatorGroupFamily {
    fn to_sql<'bytes>(&'bytes self, out: &mut Output<'bytes, '_, Sqlite>) -> serialize::Result {
        out.set_value(self.stored_name());
        Ok(IsNull::No)
    }
}

impl TryFrom<String> for IndicatorGroupFamily {
    type Error = UnknownStoredName;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        match stored.as_str() {
            "appearance_presets" => Ok(IndicatorGroupFamily::Theme),
            "apptainer_containers" => Ok(IndicatorGroupFamily::ApptainerContainers),
            "audio" => Ok(IndicatorGroupFamily::Audio),
            "capture" => Ok(IndicatorGroupFamily::Capture),
            "bluetooth_adapters" => Ok(IndicatorGroupFamily::BluetoothAdapters),
            "caldav" => Ok(IndicatorGroupFamily::Caldav),
            "cgroup_memory_limits" => Ok(IndicatorGroupFamily::CgroupMemoryLimits),
            "ci_runs" => Ok(IndicatorGroupFamily::CiRuns),
            "claude_usage" => Ok(IndicatorGroupFamily::ClaudeUsage),
            "clock" => Ok(IndicatorGroupFamily::Clock),
            "color_temperature" => Ok(IndicatorGroupFamily::ColorTemperature),
            "compute" => Ok(IndicatorGroupFamily::Compute),
            "copilot_usage" => Ok(IndicatorGroupFamily::CopilotUsage),
            "dark_mode" => Ok(IndicatorGroupFamily::DarkMode),
            "docker_engines" => Ok(IndicatorGroupFamily::DockerEngines),
            "ethernet_ports" => Ok(IndicatorGroupFamily::EthernetPorts),
            "flatpak_sandboxes" => Ok(IndicatorGroupFamily::FlatpakSandboxes),
            "gamepad" => Ok(IndicatorGroupFamily::Gamepad),
            "global_menu_switch" => Ok(IndicatorGroupFamily::WindowMenuBarSwitch),
            "gpu" => Ok(IndicatorGroupFamily::Gpu),
            "group_menu_settings" => Ok(IndicatorGroupFamily::Menus),
            "group_menu_behaviour" => Ok(IndicatorGroupFamily::GroupMenuBehaviour),
            "home_area" => Ok(IndicatorGroupFamily::HomeArea),
            "home_assistant" => Ok(IndicatorGroupFamily::HomeAssistant),
            "idle_timeouts" => Ok(IndicatorGroupFamily::IdleTimeouts),
            "incus_instances" => Ok(IndicatorGroupFamily::IncusInstances),
            "app_launchers" => Ok(IndicatorGroupFamily::AppLaunchers),
            "launcher_settings" => Ok(IndicatorGroupFamily::LauncherSettings),
            "microvm_guests" => Ok(IndicatorGroupFamily::MicrovmGuests),
            "llama_server" => Ok(IndicatorGroupFamily::LlamaServer),
            "location" => Ok(IndicatorGroupFamily::Location),
            "login_session" => Ok(IndicatorGroupFamily::LoginSession),
            "lxc_containers" => Ok(IndicatorGroupFamily::LxcContainers),
            "media" => Ok(IndicatorGroupFamily::Media),
            "memory_board" => Ok(IndicatorGroupFamily::MemoryBoard),
            "mobile_modems" => Ok(IndicatorGroupFamily::MobileModems),
            "monitor" => Ok(IndicatorGroupFamily::Monitor),
            "steam_downloads" => Ok(IndicatorGroupFamily::SteamDownloads),
            "steam_game" => Ok(IndicatorGroupFamily::SteamGame),
            "steam_tools" => Ok(IndicatorGroupFamily::SteamTools),
            "steam_collection" => Ok(IndicatorGroupFamily::SteamCollection),
            "steam_filtered_collections" => Ok(IndicatorGroupFamily::SteamFilteredCollections),
            "compositor_styling" => Ok(IndicatorGroupFamily::Windows),
            "notification" => Ok(IndicatorGroupFamily::Notification),
            "nspawn_containers" => Ok(IndicatorGroupFamily::NspawnContainers),
            "open_router_credit" => Ok(IndicatorGroupFamily::OpenRouterCredit),
            "notification_settings" => Ok(IndicatorGroupFamily::NotificationPopups),
            "urgency_sounds" => Ok(IndicatorGroupFamily::UrgencySounds),
            "category_sounds" => Ok(IndicatorGroupFamily::CategorySounds),
            "panel_settings" => Ok(IndicatorGroupFamily::Panels),
            "screen_edge" => Ok(IndicatorGroupFamily::ScreenEdge),
            "tooltip_settings" => Ok(IndicatorGroupFamily::Tooltips),
            "window_list_settings" => Ok(IndicatorGroupFamily::WindowListSettings),
            "message_buses" => Ok(IndicatorGroupFamily::MessageBuses),
            "pending_upgrades" => Ok(IndicatorGroupFamily::PendingUpgrades),
            "clamav_protection" => Ok(IndicatorGroupFamily::ClamavProtection),
            "clipboard" => Ok(IndicatorGroupFamily::Clipboard),
            "physical_drive" => Ok(IndicatorGroupFamily::PhysicalDrive),
            "portable_device" => Ok(IndicatorGroupFamily::PortableDevice),
            "podman_engines" => Ok(IndicatorGroupFamily::PodmanEngines),
            "power" => Ok(IndicatorGroupFamily::Power),
            "quiet_schedule" => Ok(IndicatorGroupFamily::QuietSchedule),
            "reachability" => Ok(IndicatorGroupFamily::Reachability),
            "session_focus" => Ok(IndicatorGroupFamily::SessionFocus),
            "session_power" => Ok(IndicatorGroupFamily::SessionPower),
            "sidebar_settings" => Ok(IndicatorGroupFamily::SidebarSettings),
            "storage_space" => Ok(IndicatorGroupFamily::StorageSpace),
            "system_journal" => Ok(IndicatorGroupFamily::SystemJournal),
            "systemd_manager" => Ok(IndicatorGroupFamily::SystemdManager),
            "tailnet" => Ok(IndicatorGroupFamily::Tailnet),
            "tray" => Ok(IndicatorGroupFamily::Tray),
            "user_journal" => Ok(IndicatorGroupFamily::UserJournal),
            "virtual_box_machines" => Ok(IndicatorGroupFamily::VirtualBoxMachines),
            "virtual_machines" => Ok(IndicatorGroupFamily::VirtualMachines),
            "vmware_machines" => Ok(IndicatorGroupFamily::VmwareMachines),
            "voice_dictation" => Ok(IndicatorGroupFamily::VoiceDictation),
            "vpn_tunnels" => Ok(IndicatorGroupFamily::VpnTunnels),
            "wallpaper" => Ok(IndicatorGroupFamily::UnsplashWallpaper),
            "waydroid_container" => Ok(IndicatorGroupFamily::WaydroidContainer),
            "weather" => Ok(IndicatorGroupFamily::Weather),
            "wifi_adapters" => Ok(IndicatorGroupFamily::WifiAdapters),
            _ => Err(UnknownStoredName {
                column: "group family",
                stored,
            }),
        }
    }
}

impl FromSql<Text, Sqlite> for IndicatorGroupFamily {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        Ok(Self::try_from(
            <String as FromSql<Text, Sqlite>>::from_sql(value)?,
        )?)
    }
}

impl AlertWatch {
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            AlertWatch::Watched => "watched",
            AlertWatch::Unwatched => "unwatched",
        }
    }
}

impl ToSql<Text, Sqlite> for AlertWatch {
    fn to_sql<'bytes>(&'bytes self, out: &mut Output<'bytes, '_, Sqlite>) -> serialize::Result {
        out.set_value(self.stored_name());
        Ok(IsNull::No)
    }
}

impl TryFrom<String> for AlertWatch {
    type Error = UnknownStoredName;

    fn try_from(stored: String) -> Result<Self, Self::Error> {
        match stored.as_str() {
            "watched" => Ok(AlertWatch::Watched),
            "unwatched" => Ok(AlertWatch::Unwatched),
            _ => Err(UnknownStoredName {
                column: "alert watch",
                stored,
            }),
        }
    }
}

impl FromSql<Text, Sqlite> for AlertWatch {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        Ok(Self::try_from(
            <String as FromSql<Text, Sqlite>>::from_sql(value)?,
        )?)
    }
}
