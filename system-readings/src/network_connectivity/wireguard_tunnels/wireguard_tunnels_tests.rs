use super::{
    wireguard_kernel_dumps::{KernelTunnel, parse_kernel_dump},
    *,
};

const NOW: u64 = 1_000_000;

const SERVER_DUMP_ROWS: &[&[&str]] = &[
    &["private", "public", "51820", "off"],
    &[
        "laptop-key",
        "(none)",
        "198.51.100.7:40211",
        "172.20.10.2/32",
        "999958",
        "12582912",
        "3145728",
        "off",
    ],
    &[
        "phone-key",
        "(none)",
        "(none)",
        "172.20.10.3/32",
        "0",
        "0",
        "0",
        "off",
    ],
];

const CLIENT_DUMP_ROWS: &[&[&str]] = &[
    &["private", "public", "43122", "off"],
    &[
        "server-key",
        "(none)",
        "203.0.113.24:51820",
        "0.0.0.0/0,::/0",
        "999963",
        "88080384",
        "12582912",
        "25",
    ],
];

fn dump_text(dump_rows: &[&[&str]]) -> String {
    dump_rows
        .iter()
        .map(|dump_row| dump_row.join("\t") + "\n")
        .collect()
}

fn parsed_dump(dump_rows: &[&[&str]]) -> KernelTunnel {
    parse_kernel_dump(&dump_text(dump_rows), NOW).unwrap()
}

#[test]
fn single_peer_routing_everything_is_a_client() {
    let kernel_tunnel = parsed_dump(CLIENT_DUMP_ROWS);
    assert_eq!(
        TunnelRole::inferred_from_peers(kernel_tunnel.listen_port, &kernel_tunnel.peers),
        TunnelRole::Client
    );
}

#[test]
fn host_route_peers_make_a_server() {
    let kernel_tunnel = parsed_dump(SERVER_DUMP_ROWS);
    assert_eq!(
        TunnelRole::inferred_from_peers(kernel_tunnel.listen_port, &kernel_tunnel.peers),
        TunnelRole::Server { listen_port: 51820 }
    );
}
