use std::time::Duration;

use bytesize::ByteSize;
use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::{
    node_tree::{ChildEvent, KeyedChildEvent},
    toggle_control::SwitchPosition,
};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::vpn_tunnel_indicators::VpnTunnelIndicatorKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopStartMenuKey},
};
use sottomano_system_readings::network_connectivity::wireguard_tunnels::{
    self, PeerEndpoint, PeerStatistics, PeerTraffic, StatisticsAccess, Tunnel, TunnelActivity,
    TunnelAddress, TunnelOrigin, TunnelRole, Wireguard,
};
use sottomano_toml_config::screen_edges::Position;
use sottomano_top_start_zone::{
    TopStartMessage,
    network_menu::{
        menu_routing::NetworkMenuMessage,
        vpn_tunnels_group::{VpnIndicatorMessage, VpnTunnelsMessage},
    },
};
use zbus::OwnedObjectPath;

use crate::showcased_group::MenuSeed;

pub const HOME_SERVER_TUNNEL_NAME: &str = "wg-home";
const LAB_TUNNEL_NAME: &str = "wg-lab";

fn network_message(message: VpnTunnelsMessage) -> PanelMenusMessage {
    PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Network(
        NetworkMenuMessage::VpnTunnels(message),
    )))
}

#[must_use]
pub fn seed(_clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(TopStartMenuKey::Network),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::VpnTunnels],
        messages: vec![network_message(tunnels_delivered(
            LabTunnelLink::Disconnected,
        ))],
    }
}

#[derive(Clone, Copy)]
enum LabTunnelLink {
    Disconnected,
    Connected,
}

fn tunnels_delivered(lab_link: LabTunnelLink) -> VpnTunnelsMessage {
    VpnTunnelsMessage::Wireguard(Ok(Wireguard {
        tunnels: vec![home_wireguard_server(), lab_wireguard_tunnel(lab_link)],
    }))
}

pub fn on_press(pressed_position: SwitchPosition) -> Vec<PanelMenusMessage> {
    let lab_link = match pressed_position {
        SwitchPosition::Off => LabTunnelLink::Connected,
        SwitchPosition::On => LabTunnelLink::Disconnected,
    };
    vec![network_message(tunnels_delivered(lab_link))]
}

fn object_path(path: &str) -> OwnedObjectPath {
    OwnedObjectPath::try_from(path).expect("static object path")
}

fn exchanged_traffic(handshake_seconds: u64, received: ByteSize, sent: ByteSize) -> PeerTraffic {
    PeerTraffic::Exchanged(PeerStatistics {
        handshake_ago: Duration::from_secs(handshake_seconds),
        received,
        sent,
    })
}

fn lab_wireguard_tunnel(lab_link: LabTunnelLink) -> Tunnel {
    let (activity, traffic) = match lab_link {
        LabTunnelLink::Disconnected => (TunnelActivity::Inactive, PeerTraffic::NeverHandshaken),
        LabTunnelLink::Connected => (
            TunnelActivity::Active {
                active_connection: object_path(
                    "/org/freedesktop/NetworkManager/ActiveConnection/9",
                ),
            },
            exchanged_traffic(3, ByteSize::kib(148), ByteSize::kib(36)),
        ),
    };
    Tunnel {
        name: LAB_TUNNEL_NAME.to_owned(),
        interface: LAB_TUNNEL_NAME.to_owned(),
        role: TunnelRole::Client,
        origin: TunnelOrigin::NetworkManager {
            settings_connection: object_path("/org/freedesktop/NetworkManager/Settings/14"),
            activity,
        },
        statistics_access: StatisticsAccess::Read,
        peers: vec![wireguard_tunnels::Peer {
            public_key: "lab-gateway-key".to_owned(),
            endpoint: PeerEndpoint::At("203.0.113.24:51820".to_owned()),
            allowed_ips: vec!["10.42.0.0/24".to_owned()],
            traffic,
        }],
    }
}

fn home_wireguard_server() -> Tunnel {
    Tunnel {
        name: HOME_SERVER_TUNNEL_NAME.to_owned(),
        interface: HOME_SERVER_TUNNEL_NAME.to_owned(),
        role: TunnelRole::Server { listen_port: 51820 },
        origin: TunnelOrigin::NetworkManager {
            settings_connection: object_path("/org/freedesktop/NetworkManager/Settings/15"),
            activity: TunnelActivity::Active {
                active_connection: object_path(
                    "/org/freedesktop/NetworkManager/ActiveConnection/10",
                ),
            },
        },
        statistics_access: StatisticsAccess::Read,
        peers: vec![
            wireguard_tunnels::Peer {
                public_key: "laptop-key".to_owned(),
                endpoint: PeerEndpoint::At("198.51.100.7:40211".to_owned()),
                allowed_ips: vec!["10.8.0.2/32".to_owned()],
                traffic: exchanged_traffic(42, ByteSize::mib(12), ByteSize::mib(3)),
            },
            wireguard_tunnels::Peer {
                public_key: "phone-key".to_owned(),
                endpoint: PeerEndpoint::Roaming,
                allowed_ips: vec!["10.8.0.3/32".to_owned()],
                traffic: PeerTraffic::NeverHandshaken,
            },
        ],
    }
}

pub fn on_hover() -> Vec<PanelMenusMessage> {
    [
        (HOME_SERVER_TUNNEL_NAME, "10.8.0.1/24"),
        (LAB_TUNNEL_NAME, "10.42.0.7/24"),
    ]
    .into_iter()
    .map(|(interface, tunnel_ip)| {
        network_message(VpnTunnelsMessage::Indicator(KeyedChildEvent {
            key: VpnTunnelIndicatorKey::WireguardTunnel {
                name: interface.to_owned(),
            },
            event: ChildEvent::Node(VpnIndicatorMessage::Address(Ok(TunnelAddress::Assigned(
                tunnel_ip.to_owned(),
            )))),
        }))
    })
    .collect()
}
