use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum VpnTunnelIndicatorKey {
    WireguardTunnel { name: String },
    VpnConnection { name: String },
}

impl Display for VpnTunnelIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            VpnTunnelIndicatorKey::WireguardTunnel { name }
            | VpnTunnelIndicatorKey::VpnConnection { name } => formatter.write_str(name),
        }
    }
}
