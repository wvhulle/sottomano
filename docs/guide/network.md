# Network

Top panel, left.

## Wi-Fi

One group per adapter.

<!-- indicators:Wi-Fi:start -->

| Indicator | Press | Popup |
|---|---|---|
| Signal |  | Link, Wi-Fi details, Hardware |
| Connection | disconnect this Wi-Fi adapter / connect this Wi-Fi adapter | Adapter, Wi-Fi details |
| IPv4 |  | Wi-Fi details, Router latency |
| IPv6 |  | Wi-Fi details, Router latency |
| DNS |  | Wi-Fi details |
| All Wi-Fi radios | turn all Wi-Fi radios off / turn all Wi-Fi radios on | Radio power |

<!-- indicators:Wi-Fi:end -->

## Mobile modem

One group per modem.

<!-- indicators:Mobile modem:start -->

| Indicator | Press | Popup |
|---|---|---|
| Signal |  | Network, Hardware |
| Connection | disconnect this modem / connect this modem | Status |
| IPv4 |  | Address |
| IPv6 |  | Address |
| Mobile data |  | Transferred |
| All mobile radios | turn all mobile radios off / turn all mobile radios on | Status |

<!-- indicators:Mobile modem:end -->

## Ethernet

One group per port.

<!-- indicators:Ethernet:start -->

| Indicator | Press | Popup |
|---|---|---|
| Link |  | Port, Ethernet details, Hardware |
| Connection | disconnect this Ethernet port / connect this Ethernet port | Port, Ethernet details |
| IPv4 |  | Ethernet details, Router latency |
| IPv6 |  | Ethernet details, Router latency |
| DNS |  | Ethernet details |

<!-- indicators:Ethernet:end -->

## Bluetooth

One group per adapter.

<!-- indicators:Bluetooth:start -->

| Indicator | Press | Popup |
|---|---|---|
| Bluetooth adapter |  | Adapter, Kernel messages |
| Bluetooth power | turn this Bluetooth adapter off / turn this Bluetooth adapter on | Status |
| Each connected device | disconnect this device | Device, Input reports, last 2 s, Link, Kernel messages, Battery |

<!-- indicators:Bluetooth:end -->

## Reachability

<!-- indicators:Reachability:start -->

| Indicator | Press | Popup |
|---|---|---|
| Connectivity |  | Connectivity |
| Download |  | Network throughput, Metered connection |
| Upload |  | Network throughput, Metered connection |
| Internet latency |  | Internet latency |

<!-- indicators:Reachability:end -->

## Tailscale

The policy file is listed once `secrets.tailscale_api_token` is set.

<!-- indicators:Tailscale:start -->

| Indicator | Press | Popup |
|---|---|---|
| Tailnet connection | turn Tailscale off / turn Tailscale on; right-click: open the Tailscale admin console | Tailnet connection, Online peers |
| This machine |  | Tailnet connection, Capabilities |
| Reachable from |  | This machine, Services hosted here, Subnet routes, Exit node used by |
| Offer as exit node | stop offering this machine as an exit node / offer this machine as an exit node | Tailnet connection |
| LAN while exiting | cut local network access through exit nodes / keep local network access through exit nodes | Tailscale exit nodes |
| Tailscale exit nodes |  | Tailscale exit nodes |
| Each exit node | stop using the exit node / use the exit node | Tailscale exit nodes |
| Policy file |  | Tailscale policy file, Grants, ACLs, SSH rules |

<!-- indicators:Tailscale:end -->

## VPN

WireGuard tunnels and the connections of NetworkManager's VPN plugins, such as OpenVPN and OpenConnect.

<!-- indicators:VPN:start -->

| Indicator | Press | Popup |
|---|---|---|
| Each WireGuard tunnel | disconnect the tunnel / connect the tunnel | WireGuard tunnel list, Tunnel address, Clients |
| Each VPN connection | disconnect the VPN / connect the VPN | NetworkManager VPNs |

<!-- indicators:VPN:end -->
