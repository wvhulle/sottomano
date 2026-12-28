use std::collections::BTreeMap;

use bytesize::ByteSize;
use chrono::TimeDelta;
use sottomano_panel_menus::{
    panel_bars::top_bar::TopBarMessage, panel_menus::menu_routing::PanelMenusMessage,
};
use sottomano_panel_nodes::group_indicators::node_tree::{ChildEvent, KeyedChildEvent};
use sottomano_surfaces::{
    background_runtime::clock::Clock,
    indicator_group_key::IndicatorGroupFamily,
    indicator_keys::tailnet_indicators::TailnetIndicatorKey,
    menu_handles::{menu_paths::MenuPath, zone_menu_keys::TopStartMenuKey},
};
use sottomano_system_readings::network_connectivity::{
    tailscale_exit_nodes::{
        ExitNodeChoices, ExitNodeLanAccess, ExitNodeOption, ExitNodeReachability,
        ExitRoutingSwitch, TailscaleExitNodes,
    },
    tailscale_inbound_access::{
        InboundAccessRule, InboundDestination, InboundPorts, TailscaleInboundAccess,
    },
    tailscale_status::{
        ExitNodeOffer, ExitNodeUse, KeyExpiry, NodeCapabilities, Peer, PeerPath, Tailnet, Tailscale,
    },
};
use sottomano_toml_config::{Config, screen_edges::Position};
use sottomano_top_start_zone::{
    TopStartMessage,
    network_menu::{
        menu_routing::NetworkMenuMessage,
        tailnet_group::{TailnetIndicatorMessage, TailnetMessage, tailnet_presses::TailnetPress},
    },
};

use crate::showcased_group::{MenuSeed, ShowcasedGroup};

const KEY_EXPIRY_DAYS: i64 = 9;
const OFFLINE_EXIT_NODE_DAYS: i64 = 14;
pub const HOME_EXIT_NODE_IP: &str = "100.88.40.2";

pub fn network_message(message: TailnetMessage) -> PanelMenusMessage {
    PanelMenusMessage::Top(TopBarMessage::Start(TopStartMessage::Network(
        NetworkMenuMessage::Tailnet(message),
    )))
}

#[must_use]
pub fn seed(clock: Clock) -> MenuSeed {
    MenuSeed {
        topic: MenuPath::from(TopStartMenuKey::Network),
        position: Position::Top,
        families: vec![IndicatorGroupFamily::Tailnet],
        messages: routed_through_home_server(ExitNodeUse::InUse, clock)
            .into_iter()
            .map(network_message)
            .collect(),
    }
}

pub fn group(config: &Config, clock: Clock) -> ShowcasedGroup {
    ShowcasedGroup::seeded(seed(clock), config, clock)
}

fn routed_through_home_server(home_server_use: ExitNodeUse, clock: Clock) -> [TailnetMessage; 2] {
    [
        TailnetMessage::Tailscale(Ok(Tailscale::Running(Box::new(home_tailnet(
            home_server_use,
            clock,
        ))))),
        TailnetMessage::ExitNodes(Ok(TailscaleExitNodes::Running(home_exit_nodes(
            home_server_use,
            clock,
        )))),
    ]
}

pub fn on_press(pressed_switch: &TailnetPress, clock: Clock) -> Vec<PanelMenusMessage> {
    let home_server_use = match pressed_switch {
        TailnetPress::SwitchExitRouting(ExitRoutingSwitch::StopUsingExitNode) => {
            ExitNodeUse::Unused
        }
        TailnetPress::SwitchExitRouting(ExitRoutingSwitch::UseExitNode { ip })
            if ip == HOME_EXIT_NODE_IP =>
        {
            ExitNodeUse::InUse
        }
        _ => return Vec::new(),
    };
    routed_through_home_server(home_server_use, clock)
        .into_iter()
        .map(network_message)
        .collect()
}

fn tailnet_peer(
    name: &str,
    ip: &str,
    os: &str,
    path: PeerPath,
    received_megabytes: u64,
    tags: &[&str],
) -> Peer {
    Peer {
        name: name.to_owned(),
        ip: ip.to_owned(),
        os: os.to_owned(),
        path,
        received_bytes: ByteSize::mib(received_megabytes).as_u64(),
        sent_bytes: ByteSize::mib(received_megabytes / 3).as_u64(),
        tags: tags.iter().map(ToString::to_string).collect(),
    }
}

fn home_tailnet(home_server_use: ExitNodeUse, clock: Clock) -> Tailnet {
    Tailnet {
        tailnet_name: "example.ts.net".to_owned(),
        own_node: tailnet_peer(
            "workstation",
            "100.101.12.4",
            "linux",
            PeerPath::Idle,
            0,
            &["tag:home"],
        ),
        online: vec![
            tailnet_peer(
                "home-server",
                "100.88.40.2",
                "linux",
                PeerPath::Direct,
                412,
                &["tag:home"],
            ),
            tailnet_peer(
                "pixel-9",
                "100.92.7.31",
                "android",
                PeerPath::Relayed {
                    region: "ams".to_owned(),
                },
                18,
                &[],
            ),
            tailnet_peer(
                "office-laptop",
                "100.70.3.9",
                "macOS",
                PeerPath::Idle,
                0,
                &["tag:work"],
            ),
        ],
        total_peers: 5,
        own_capabilities: NodeCapabilities {
            unscoped_features: [
                "file-sharing",
                "https",
                "ssh",
                "ssh-env-vars",
                "tailnet-lock",
            ]
            .map(str::to_owned)
            .to_vec(),
            scoped_by_namespace: BTreeMap::from([(
                "services".to_owned(),
                ["jellyfin", "nextcloud", "vaultwarden"]
                    .map(str::to_owned)
                    .to_vec(),
            )]),
        },
        exit_offer: ExitNodeOffer::NotOffered,
        exit_node_use: home_server_use,
        key_expiry: KeyExpiry::At(clock.utc() + TimeDelta::days(KEY_EXPIRY_DAYS)),
        health_warnings: Vec::new(),
    }
}

fn home_exit_nodes(home_server_use: ExitNodeUse, clock: Clock) -> ExitNodeChoices {
    ExitNodeChoices {
        options: vec![
            ExitNodeOption {
                name: "home-server".to_owned(),
                ip: HOME_EXIT_NODE_IP.to_owned(),
                reachability: ExitNodeReachability::Online,
                node_use: home_server_use,
            },
            ExitNodeOption {
                name: "office-laptop".to_owned(),
                ip: "100.70.3.9".to_owned(),
                reachability: ExitNodeReachability::OfflineSince(
                    clock.utc() - TimeDelta::days(OFFLINE_EXIT_NODE_DAYS),
                ),
                node_use: ExitNodeUse::Unused,
            },
        ],
        offer: ExitNodeOffer::NotOffered,
        lan_access: ExitNodeLanAccess::Allowed,
    }
}

pub fn on_hover() -> Vec<PanelMenusMessage> {
    vec![network_message(TailnetMessage::Indicator(
        KeyedChildEvent {
            key: TailnetIndicatorKey::InboundAccess,
            event: ChildEvent::Node(TailnetIndicatorMessage::InboundAccess(Ok(
                TailscaleInboundAccess {
                    rules: vec![
                        InboundAccessRule {
                            source_name: "home-server".to_owned(),
                            destination: InboundDestination::ThisMachine,
                            ports: InboundPorts::All,
                        },
                        InboundAccessRule {
                            source_name: "office-laptop".to_owned(),
                            destination: InboundDestination::ThisMachine,
                            ports: InboundPorts::Single(443),
                        },
                        InboundAccessRule {
                            source_name: "office-laptop".to_owned(),
                            destination: InboundDestination::HostedService {
                                service_name: "nextcloud".to_owned(),
                            },
                            ports: InboundPorts::Single(443),
                        },
                        InboundAccessRule {
                            source_name: "pixel-9".to_owned(),
                            destination: InboundDestination::ExitNodeInternet,
                            ports: InboundPorts::All,
                        },
                    ],
                },
            ))),
        },
    ))]
}
