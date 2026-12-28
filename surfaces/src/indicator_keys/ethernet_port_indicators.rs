use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum EthernetPortIndicatorKey {
    Link,
    Connection,
    Ipv4Address,
    Ipv6Address,
    Dns,
}

impl Display for EthernetPortIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            EthernetPortIndicatorKey::Link => "Link",
            EthernetPortIndicatorKey::Connection => "Connection",
            EthernetPortIndicatorKey::Ipv4Address => "IPv4",
            EthernetPortIndicatorKey::Ipv6Address => "IPv6",
            EthernetPortIndicatorKey::Dns => "DNS",
        })
    }
}
