use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        icmp_internet_latency::InternetLatencySource,
        nm_uplink_connectivity::UplinkConnectivitySource,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ReachabilityIndicatorKey {
    UplinkConnectivity,
    Download,
    Upload,
    InternetLatency,
}

impl Display for ReachabilityIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(match self {
            ReachabilityIndicatorKey::UplinkConnectivity => UplinkConnectivitySource::NAME,
            ReachabilityIndicatorKey::Download => "Download",
            ReachabilityIndicatorKey::Upload => "Upload",
            ReachabilityIndicatorKey::InternetLatency => InternetLatencySource::NAME,
        })
    }
}
