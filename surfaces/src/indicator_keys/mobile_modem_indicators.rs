use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MobileModemIndicatorKey {
    Signal,
    Connection,
    Ipv4Address,
    Ipv6Address,
    MobileData,
    AllRadios,
}

impl Display for MobileModemIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            MobileModemIndicatorKey::Signal => "Signal",
            MobileModemIndicatorKey::Connection => "Connection",
            MobileModemIndicatorKey::Ipv4Address => "IPv4",
            MobileModemIndicatorKey::Ipv6Address => "IPv6",
            MobileModemIndicatorKey::MobileData => "Mobile data",
            MobileModemIndicatorKey::AllRadios => "All mobile radios",
        })
    }
}
