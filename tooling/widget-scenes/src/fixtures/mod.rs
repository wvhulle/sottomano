use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sottomano_menus::{
    bottom_end_zone::{
        BottomEndMessage,
        virtualization_menu::{
            menu_routing::VirtualizationMenuMessage, podman_engines_group::PodmanEnginesMessage,
        },
    },
    group_indicators::indicator_group_interaction::IndicatorGroupInteraction,
    panel_menus::menu_routing::PanelMenusMessage,
    top_start_zone::{
        TopStartMessage,
        network_menu::{
            menu_routing::NetworkMenuMessage,
            tailnet_group::{
                TailnetMessage, exit_node_rows::ExitNodeRowsMessage,
                tailnet_presses::TailnetRowMessage,
            },
            vpn_tunnels_group::{
                VpnTunnelsMessage, vpn_connection::VpnConnectionMessage,
                wireguard_tunnel::WireguardTunnelMessage,
            },
        },
    },
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_identity::{
        IndicatorGroupFamily, IndicatorGroupIdentity, IndicatorGroupInstance,
    },
};
use sottomano_system_readings::steam_client_files::steam_log_lines::SteamAppId;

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
    let IndicatorGroupInteraction::PanelMenus(pressed) = pressed_control else {
        return Vec::new();
    };
    let replies = match pressed {
        PanelMenusMessage::TopStart(TopStartMessage::Network(NetworkMenuMessage::Tailnet(
            TailnetMessage::ExitNodeRows(ExitNodeRowsMessage::Choice(
                _,
                TailnetRowMessage::Press(press),
            ))
            | TailnetMessage::ExitOffer(TailnetRowMessage::Press(press)),
        ))) => tailnet::on_press(press, clock),
        PanelMenusMessage::TopStart(TopStartMessage::Network(NetworkMenuMessage::VpnTunnels(
            VpnTunnelsMessage::Tunnel(_, WireguardTunnelMessage::Switch(switch))
            | VpnTunnelsMessage::Connection(_, VpnConnectionMessage::Switch(switch)),
        ))) => vpn_tunnels::on_press(switch),
        PanelMenusMessage::BottomEnd(BottomEndMessage::Virtualization(
            VirtualizationMenuMessage::PodmanEngines(PodmanEnginesMessage::Container(
                container_name,
                message,
            )),
        )) => podman_engines::on_press(container_name, message, clock),
        _ => Vec::new(),
    };
    replies
        .into_iter()
        .map(ShowcaseMessage::PanelMenus)
        .collect()
}

#[must_use]
pub fn hover_fetch_replies(hovered_group: &IndicatorGroupIdentity) -> Vec<ShowcaseMessage> {
    let replies = match hovered_group.family {
        IndicatorGroupFamily::Compute => compute::on_hover(),
        IndicatorGroupFamily::MemoryBoard => memory_board::on_hover(),
        IndicatorGroupFamily::VoiceDictation => voice_dictation::on_hover(),
        IndicatorGroupFamily::Tailnet => tailnet::on_hover(),
        IndicatorGroupFamily::VpnTunnels => vpn_tunnels::on_hover(),
        IndicatorGroupFamily::SteamGame => match &hovered_group.instance {
            IndicatorGroupInstance::Durable(app_number) => steam_client::on_hover(SteamAppId {
                number: app_number
                    .parse()
                    .expect("Steam game groups are keyed by their app number"),
            }),
            IndicatorGroupInstance::Sole | IndicatorGroupInstance::Session { .. } => Vec::new(),
        },
        IndicatorGroupFamily::LoginSession => login_session::on_hover(),
        _ => Vec::new(),
    };
    replies
        .into_iter()
        .map(ShowcaseMessage::PanelMenus)
        .collect()
}
