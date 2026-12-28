use std::fmt::{Display, Formatter, Result as FmtResult};

use serde::{Deserialize, Serialize};
use sottomano_system_readings::{
    Source,
    network_connectivity::{
        tailscale_exit_nodes::TailscaleExitNodesSource, tailscale_status::TailscaleSource,
    },
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum TailnetIndicatorKey {
    Membership,
    OwnNode,
    InboundAccess,
    PolicyFile,
    ExitOffer,
    ExitNode { name: String },
    ExitLanAccess,
    ExitNodesProblem,
}

impl Display for TailnetIndicatorKey {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        match self {
            TailnetIndicatorKey::Membership => formatter.write_str(TailscaleSource::NAME),
            TailnetIndicatorKey::OwnNode => formatter.write_str("This machine"),
            TailnetIndicatorKey::InboundAccess => formatter.write_str("Reachable from"),
            TailnetIndicatorKey::PolicyFile => formatter.write_str("Policy file"),
            TailnetIndicatorKey::ExitOffer => formatter.write_str("Offer as exit node"),
            TailnetIndicatorKey::ExitNode { name } => write!(formatter, "Exit via {name}"),
            TailnetIndicatorKey::ExitLanAccess => formatter.write_str("LAN while exiting"),
            TailnetIndicatorKey::ExitNodesProblem => {
                formatter.write_str(TailscaleExitNodesSource::NAME)
            }
        }
    }
}
