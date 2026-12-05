use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sottomano_menus::{
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::{
        gaming_menu::menu_routing::GamingMenuInteraction,
        hardware_menu::menu_routing::HardwareMenuInteraction,
        media_menu::menu_routing::MediaMenuInteraction, menu_routing::PanelMenusInteraction,
        network_menu::menu_routing::NetworkMenuInteraction,
        session_menu::menu_routing::SessionMenuInteraction,
        virtualization_menu::menu_routing::VirtualizationMenuInteraction,
    },
};
use sottomano_surfaces::background_runtime::clock::Clock;

use crate::showcase_message::ShowcaseMessage;

pub const LIVE_INTERVAL: Duration = Duration::from_millis(1500);
const SHOWCASE_EPOCH_UNIX_SECONDS: u64 = 1_781_517_600;

#[must_use]
pub fn showcase_epoch() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(SHOWCASE_EPOCH_UNIX_SECONDS)
}

#[must_use]
pub fn sample(clock: Clock) -> u32 {
    let elapsed = clock
        .wall
        .duration_since(showcase_epoch())
        .expect("showcase clocks advance from the showcase epoch");
    u32::try_from(elapsed.as_millis() / LIVE_INTERVAL.as_millis())
        .expect("a showcase runs for fewer than u32::MAX live intervals")
}

pub fn cycled<T: Copy>(values: &[T], tick: u32) -> T {
    values[usize::try_from(tick).expect("usize holds a u32 on supported targets") % values.len()]
}

pub fn unchanging() -> Vec<ShowcaseMessage> {
    Vec::new()
}
pub mod app_launcher;
pub mod appearance_presets;
pub mod apptainer_containers;
pub mod audio;
pub mod bundled_app_icons;
pub mod caldav;
pub mod cgroup_memory_limits;
pub mod ci_runner_tasks;
pub mod claude_usage;
pub mod compute;
pub mod dark_mode;
pub mod desktop_session;
pub mod docker_engines;
pub mod flatpak_sandboxes;
pub mod gamepad;
pub mod group_menu_members;
pub mod host_hardware;
pub mod idle_lock;
pub mod incus_instances;
pub mod location;
pub mod login_session;
pub mod lxc_containers;
pub mod media;
pub mod memory_board;
pub mod microvm_guests;
pub mod notification_toasts;
pub mod nspawn_containers;
pub mod podman_engines;
pub mod session_focus;
pub mod shell_settings;
pub mod steam_client;
pub mod systemd_service_units;
pub mod tailnet;
pub mod virtual_machines;
pub mod virtualbox_machines;
pub mod vmware_machines;
pub mod voice_dictation;
pub mod vpn_tunnels;
pub mod wallpaper;
pub mod waydroid_container;
pub mod weather;
pub mod window_menu_bar;

#[must_use]
pub fn press_replies(
    pressed_control: &IndicatorGroupInteraction,
    clock: Clock,
) -> Vec<ShowcaseMessage> {
    match pressed_control {
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Network(
            NetworkMenuInteraction::Tailnet(interaction),
        )) => tailnet::on_press(interaction, clock)
            .into_iter()
            .map(ShowcaseMessage::Tailnet)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Network(
            NetworkMenuInteraction::VpnTunnels(interaction),
        )) => vpn_tunnels::on_press(interaction)
            .into_iter()
            .map(ShowcaseMessage::VpnTunnels)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Virtualization(
            VirtualizationMenuInteraction::PodmanEngines(interaction),
        )) => podman_engines::on_press(interaction, clock)
            .into_iter()
            .map(ShowcaseMessage::PodmanEngines)
            .collect(),
        _ => Vec::new(),
    }
}

#[must_use]
pub fn hover_fetch_replies(started_fetch: &IndicatorGroupInteraction) -> Vec<ShowcaseMessage> {
    match started_fetch {
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Hardware(
            HardwareMenuInteraction::Compute(interaction),
        )) => compute::on_hover(*interaction)
            .into_iter()
            .map(ShowcaseMessage::Compute)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Hardware(
            HardwareMenuInteraction::MemoryBoard(interaction),
        )) => memory_board::on_hover(*interaction)
            .into_iter()
            .map(ShowcaseMessage::MemoryBoard)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Media(
            MediaMenuInteraction::VoiceDictation(interaction),
        )) => voice_dictation::on_hover(interaction)
            .into_iter()
            .map(ShowcaseMessage::VoiceDictation)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Network(
            NetworkMenuInteraction::Tailnet(interaction),
        )) => tailnet::on_hover(interaction)
            .into_iter()
            .map(ShowcaseMessage::Tailnet)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Network(
            NetworkMenuInteraction::VpnTunnels(interaction),
        )) => vpn_tunnels::on_hover(interaction)
            .into_iter()
            .map(ShowcaseMessage::VpnTunnels)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Gaming(
            GamingMenuInteraction::SteamGames(interaction),
        )) => steam_client::on_hover(*interaction)
            .into_iter()
            .map(ShowcaseMessage::SteamGames)
            .collect(),
        IndicatorGroupInteraction::PanelMenus(PanelMenusInteraction::Session(
            SessionMenuInteraction::LoginSession(interaction),
        )) => login_session::on_hover(*interaction)
            .into_iter()
            .map(ShowcaseMessage::LoginSession)
            .collect(),
        _ => Vec::new(),
    }
}
