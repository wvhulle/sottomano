use diesel::{
    deserialize::{self, FromSql},
    serialize::{self, IsNull, Output, ToSql},
    sql_types::Text,
    sqlite::{Sqlite, SqliteValue},
};
use thiserror::Error;

use crate::{
    hover_cards::hover_card_body::shown_hover_card::AlertWatch,
    indicator_group_identity::IndicatorGroupFamily,
};

#[derive(Debug, Error)]
#[error("stored {column} {stored:?} names no known variant")]
pub struct UnknownStoredName {
    pub column: &'static str,
    pub stored: String,
}

fn stored_variant<Variant: Copy>(
    all_variants: &[Variant],
    stored_name_of: fn(Variant) -> &'static str,
    column: &'static str,
    value: SqliteValue<'_, '_, '_>,
) -> deserialize::Result<Variant> {
    let stored = <String as FromSql<Text, Sqlite>>::from_sql(value)?;
    all_variants
        .iter()
        .copied()
        .find(|variant| stored_name_of(*variant) == stored)
        .ok_or_else(|| UnknownStoredName { column, stored }.into())
}

pub const ALL_FAMILIES: [IndicatorGroupFamily; 73] = [
    IndicatorGroupFamily::AppearancePresets,
    IndicatorGroupFamily::ApptainerContainers,
    IndicatorGroupFamily::Audio,
    IndicatorGroupFamily::BluetoothAdapters,
    IndicatorGroupFamily::Caldav,
    IndicatorGroupFamily::CgroupMemoryLimits,
    IndicatorGroupFamily::CiRuns,
    IndicatorGroupFamily::ClaudeUsage,
    IndicatorGroupFamily::Clock,
    IndicatorGroupFamily::ColorTemperature,
    IndicatorGroupFamily::Compute,
    IndicatorGroupFamily::CopilotUsage,
    IndicatorGroupFamily::DarkMode,
    IndicatorGroupFamily::DockerEngines,
    IndicatorGroupFamily::EthernetPorts,
    IndicatorGroupFamily::FlatpakSandboxes,
    IndicatorGroupFamily::Gamepad,
    IndicatorGroupFamily::WindowMenuBarSwitch,
    IndicatorGroupFamily::Gpu,
    IndicatorGroupFamily::GroupMenuSettings,
    IndicatorGroupFamily::GroupMenuBehaviour,
    IndicatorGroupFamily::HomeArea,
    IndicatorGroupFamily::HomeAssistant,
    IndicatorGroupFamily::IdleTimeouts,
    IndicatorGroupFamily::IncusInstances,
    IndicatorGroupFamily::LauncherSettings,
    IndicatorGroupFamily::MicrovmGuests,
    IndicatorGroupFamily::LlamaServer,
    IndicatorGroupFamily::Location,
    IndicatorGroupFamily::LoginSession,
    IndicatorGroupFamily::LxcContainers,
    IndicatorGroupFamily::Media,
    IndicatorGroupFamily::MemoryBoard,
    IndicatorGroupFamily::MobileModems,
    IndicatorGroupFamily::Monitor,
    IndicatorGroupFamily::SteamDownloads,
    IndicatorGroupFamily::SteamGame,
    IndicatorGroupFamily::SteamTools,
    IndicatorGroupFamily::CompositorStyling,
    IndicatorGroupFamily::Notification,
    IndicatorGroupFamily::NspawnContainers,
    IndicatorGroupFamily::OpenRouterCredit,
    IndicatorGroupFamily::NotificationSettings,
    IndicatorGroupFamily::PanelSettings,
    IndicatorGroupFamily::ScreenEdge,
    IndicatorGroupFamily::TooltipSettings,
    IndicatorGroupFamily::WindowListSettings,
    IndicatorGroupFamily::MessageBuses,
    IndicatorGroupFamily::PendingUpgrades,
    IndicatorGroupFamily::PhysicalDrive,
    IndicatorGroupFamily::PortableDevice,
    IndicatorGroupFamily::PodmanEngines,
    IndicatorGroupFamily::Power,
    IndicatorGroupFamily::QuietSchedule,
    IndicatorGroupFamily::Reachability,
    IndicatorGroupFamily::SessionFocus,
    IndicatorGroupFamily::SessionPower,
    IndicatorGroupFamily::SidebarSettings,
    IndicatorGroupFamily::StorageSpace,
    IndicatorGroupFamily::SystemJournal,
    IndicatorGroupFamily::SystemdManager,
    IndicatorGroupFamily::Tailnet,
    IndicatorGroupFamily::Tray,
    IndicatorGroupFamily::UserJournal,
    IndicatorGroupFamily::VirtualBoxMachines,
    IndicatorGroupFamily::VirtualMachines,
    IndicatorGroupFamily::VmwareMachines,
    IndicatorGroupFamily::VoiceDictation,
    IndicatorGroupFamily::VpnTunnels,
    IndicatorGroupFamily::Wallpaper,
    IndicatorGroupFamily::WaydroidContainer,
    IndicatorGroupFamily::Weather,
    IndicatorGroupFamily::WifiAdapters,
];

impl IndicatorGroupFamily {
    #[must_use]
    pub const fn stored_name(self) -> &'static str {
        match self {
            IndicatorGroupFamily::AppearancePresets => "appearance_presets",
            IndicatorGroupFamily::ApptainerContainers => "apptainer_containers",
            IndicatorGroupFamily::Audio => "audio",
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
            IndicatorGroupFamily::GroupMenuSettings => "group_menu_settings",
            IndicatorGroupFamily::GroupMenuBehaviour => "group_menu_behaviour",
            IndicatorGroupFamily::HomeArea => "home_area",
            IndicatorGroupFamily::HomeAssistant => "home_assistant",
            IndicatorGroupFamily::IdleTimeouts => "idle_timeouts",
            IndicatorGroupFamily::IncusInstances => "incus_instances",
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
            IndicatorGroupFamily::CompositorStyling => "compositor_styling",
            IndicatorGroupFamily::Notification => "notification",
            IndicatorGroupFamily::NspawnContainers => "nspawn_containers",
            IndicatorGroupFamily::OpenRouterCredit => "open_router_credit",
            IndicatorGroupFamily::NotificationSettings => "notification_settings",
            IndicatorGroupFamily::PanelSettings => "panel_settings",
            IndicatorGroupFamily::ScreenEdge => "screen_edge",
            IndicatorGroupFamily::TooltipSettings => "tooltip_settings",
            IndicatorGroupFamily::WindowListSettings => "window_list_settings",
            IndicatorGroupFamily::MessageBuses => "message_buses",
            IndicatorGroupFamily::PendingUpgrades => "pending_upgrades",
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
            IndicatorGroupFamily::Wallpaper => "wallpaper",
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

impl FromSql<Text, Sqlite> for IndicatorGroupFamily {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        stored_variant(
            &ALL_FAMILIES,
            IndicatorGroupFamily::stored_name,
            "group family",
            value,
        )
    }
}

pub const ALL_ALERT_WATCHES: [AlertWatch; 2] = [AlertWatch::Watched, AlertWatch::Unwatched];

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

impl FromSql<Text, Sqlite> for AlertWatch {
    fn from_sql(value: SqliteValue<'_, '_, '_>) -> deserialize::Result<Self> {
        stored_variant(
            &ALL_ALERT_WATCHES,
            AlertWatch::stored_name,
            "alert watch",
            value,
        )
    }
}

#[cfg(test)]
mod variant_list_tests {
    use std::{collections::BTreeSet, mem::variant_count};

    use super::{ALL_ALERT_WATCHES, ALL_FAMILIES};
    use crate::{
        hover_cards::hover_card_body::shown_hover_card::AlertWatch,
        indicator_group_identity::IndicatorGroupFamily,
    };

    #[test]
    fn every_family_is_listed_once_under_a_distinct_stored_name() {
        assert_eq!(ALL_FAMILIES.len(), variant_count::<IndicatorGroupFamily>());
        let stored_names: BTreeSet<&str> = ALL_FAMILIES
            .iter()
            .map(|family| family.stored_name())
            .collect();
        assert_eq!(stored_names.len(), ALL_FAMILIES.len());
    }

    #[test]
    fn every_alert_watch_is_listed_once_under_a_distinct_stored_name() {
        assert_eq!(ALL_ALERT_WATCHES.len(), variant_count::<AlertWatch>());
        let stored_names: BTreeSet<&str> = ALL_ALERT_WATCHES
            .iter()
            .map(|watch| watch.stored_name())
            .collect();
        assert_eq!(stored_names.len(), ALL_ALERT_WATCHES.len());
    }
}
