use sottomano_surfaces::indicator_group_identity::IndicatorGroupFamily;

use super::GroupMenuTopic;

#[must_use]
pub fn stored_family_topic(stored_family: &str) -> Option<GroupMenuTopic> {
    match stored_family {
        "caldav" | "clock" | "location" | "notification" | "quiet_schedule" | "session_focus"
        | "weather" => Some(GroupMenuTopic::Agenda),
        "color_temperature" | "dark_mode" | "monitor" | "wallpaper" => {
            Some(GroupMenuTopic::Display)
        }
        "gamepad" | "steam_downloads" | "steam_game" | "steam_tools" => {
            Some(GroupMenuTopic::Gaming)
        }
        "compute" | "gpu" | "memory_board" | "power" => Some(GroupMenuTopic::Hardware),
        "audio" | "media" | "voice_dictation" => Some(GroupMenuTopic::Media),
        "bluetooth_adapters" | "ethernet_ports" | "mobile_modems" | "reachability" | "tailnet"
        | "vpn_tunnels" | "wifi_adapters" => Some(GroupMenuTopic::Network),
        "ci_runs" | "claude_usage" | "copilot_usage" | "llama_server" | "open_router_credit"
        | "pending_upgrades" | "system_journal" | "systemd_manager" | "user_journal" => {
            Some(GroupMenuTopic::Services)
        }
        "idle_timeouts" | "login_session" | "tray" => Some(GroupMenuTopic::Session),
        "appearance_presets"
        | "group_menu_settings"
        | "group_menu_behaviour"
        | "launcher_settings"
        | "compositor_styling"
        | "notification_settings"
        | "panel_settings"
        | "screen_edge"
        | "tooltip_settings"
        | "window_list_settings"
        | "sidebar_settings" => Some(GroupMenuTopic::Settings),
        "physical_drive" | "portable_device" | "storage_space" => Some(GroupMenuTopic::Storage),
        "apptainer_containers"
        | "cgroup_memory_limits"
        | "docker_engines"
        | "flatpak_sandboxes"
        | "incus_instances"
        | "microvm_guests"
        | "lxc_containers"
        | "nspawn_containers"
        | "podman_engines"
        | "virtual_box_machines"
        | "virtual_machines"
        | "vmware_machines"
        | "waydroid_container" => Some(GroupMenuTopic::Virtualization),
        "window_menu_bar_switch" => Some(GroupMenuTopic::WindowMenuBar),
        _ => None,
    }
}

#[must_use]
pub fn family_topic(family: IndicatorGroupFamily) -> GroupMenuTopic {
    stored_family_topic(<&'static str>::from(family))
        .expect("every indicator group family is listed under a menu topic")
}
