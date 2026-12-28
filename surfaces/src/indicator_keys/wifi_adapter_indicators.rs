use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WifiAdapterIndicatorKey {
    Signal,
    Connection,
    Ipv4Address,
    Ipv6Address,
    Dns,
    AllRadios,
}

impl Display for WifiAdapterIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            WifiAdapterIndicatorKey::Signal => "Signal",
            WifiAdapterIndicatorKey::Connection => "Connection",
            WifiAdapterIndicatorKey::Ipv4Address => "IPv4",
            WifiAdapterIndicatorKey::Ipv6Address => "IPv6",
            WifiAdapterIndicatorKey::Dns => "DNS",
            WifiAdapterIndicatorKey::AllRadios => "All Wi-Fi radios",
        })
    }
}
