use serde::{Deserialize, Serialize};

use super::{IndicatorPath, PlacedChild};
use crate::{
    indicator_keys::{
        bluetooth_adapter_indicators::BluetoothAdapterIndicatorKey, child_identity::ChildIdentity,
        ethernet_port_indicators::EthernetPortIndicatorKey,
        mobile_modem_indicators::MobileModemIndicatorKey,
        reachability_indicators::ReachabilityIndicatorKey, tailnet_indicators::TailnetIndicatorKey,
        vpn_tunnel_indicators::VpnTunnelIndicatorKey,
        wifi_adapter_indicators::WifiAdapterIndicatorKey,
    },
    menu_handles::menu_group_keys::NetworkGroupKey,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NetworkIndicatorPath {
    WifiAdapter(String, WifiAdapterIndicatorKey),
    MobileModem(String, MobileModemIndicatorKey),
    EthernetPort(String, EthernetPortIndicatorKey),
    BluetoothAdapter(String, BluetoothAdapterIndicatorKey),
    Reachability(ReachabilityIndicatorKey),
    Tailnet(TailnetIndicatorKey),
    VpnTunnels(VpnTunnelIndicatorKey),
}

impl From<&NetworkIndicatorPath> for NetworkGroupKey {
    fn from(path: &NetworkIndicatorPath) -> Self {
        match path {
            NetworkIndicatorPath::WifiAdapter(adapter, _) => {
                NetworkGroupKey::WifiAdapter(adapter.clone())
            }
            NetworkIndicatorPath::MobileModem(modem, _) => {
                NetworkGroupKey::MobileModem(modem.clone())
            }
            NetworkIndicatorPath::EthernetPort(port, _) => {
                NetworkGroupKey::EthernetPort(port.clone())
            }
            NetworkIndicatorPath::BluetoothAdapter(adapter, _) => {
                NetworkGroupKey::BluetoothAdapter(adapter.clone())
            }
            NetworkIndicatorPath::Reachability(_) => NetworkGroupKey::Reachability,
            NetworkIndicatorPath::Tailnet(_) => NetworkGroupKey::Tailnet,
            NetworkIndicatorPath::VpnTunnels(_) => NetworkGroupKey::VpnTunnels,
        }
    }
}

impl<'path> From<&'path NetworkIndicatorPath> for &'path dyn ChildIdentity {
    fn from(path: &'path NetworkIndicatorPath) -> Self {
        match path {
            NetworkIndicatorPath::WifiAdapter(_, child) => child,
            NetworkIndicatorPath::MobileModem(_, child) => child,
            NetworkIndicatorPath::EthernetPort(_, child) => child,
            NetworkIndicatorPath::BluetoothAdapter(_, child) => child,
            NetworkIndicatorPath::Reachability(child) => child,
            NetworkIndicatorPath::Tailnet(child) => child,
            NetworkIndicatorPath::VpnTunnels(child) => child,
        }
    }
}

impl From<PlacedChild<NetworkGroupKey, WifiAdapterIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<NetworkGroupKey, WifiAdapterIndicatorKey>) -> Self {
        let NetworkGroupKey::WifiAdapter(adapter) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Network(NetworkIndicatorPath::WifiAdapter(adapter, placed.child))
    }
}

impl From<PlacedChild<NetworkGroupKey, MobileModemIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<NetworkGroupKey, MobileModemIndicatorKey>) -> Self {
        let NetworkGroupKey::MobileModem(modem) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Network(NetworkIndicatorPath::MobileModem(modem, placed.child))
    }
}

impl From<PlacedChild<NetworkGroupKey, EthernetPortIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<NetworkGroupKey, EthernetPortIndicatorKey>) -> Self {
        let NetworkGroupKey::EthernetPort(port) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Network(NetworkIndicatorPath::EthernetPort(port, placed.child))
    }
}

impl From<PlacedChild<NetworkGroupKey, BluetoothAdapterIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<NetworkGroupKey, BluetoothAdapterIndicatorKey>) -> Self {
        let NetworkGroupKey::BluetoothAdapter(adapter) = placed.group else {
            unreachable!("these indicators belong to another group")
        };
        IndicatorPath::Network(NetworkIndicatorPath::BluetoothAdapter(
            adapter,
            placed.child,
        ))
    }
}

impl From<PlacedChild<NetworkGroupKey, ReachabilityIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<NetworkGroupKey, ReachabilityIndicatorKey>) -> Self {
        IndicatorPath::Network(NetworkIndicatorPath::Reachability(placed.child))
    }
}

impl From<PlacedChild<NetworkGroupKey, TailnetIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<NetworkGroupKey, TailnetIndicatorKey>) -> Self {
        IndicatorPath::Network(NetworkIndicatorPath::Tailnet(placed.child))
    }
}

impl From<PlacedChild<NetworkGroupKey, VpnTunnelIndicatorKey>> for IndicatorPath {
    fn from(placed: PlacedChild<NetworkGroupKey, VpnTunnelIndicatorKey>) -> Self {
        IndicatorPath::Network(NetworkIndicatorPath::VpnTunnels(placed.child))
    }
}
